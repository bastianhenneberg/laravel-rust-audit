import { setLayoutProps } from '@inertiajs/react';
import { render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import { type AuditShownEntry } from '@/wayfinder/pages';

import Show from '../../pages/vendor/audit/Show';
import { isolated } from '../../vendor/audit/format';
import { type MessageKey, messages } from '../../vendor/audit/i18n';
import { entry, index, inLocale, Ui } from '../ui';

describe.each(['de', 'en'])('Show (%s)', (locale) => {
    const t = (key: MessageKey, replace: Record<string, string> = {}) =>
        Object.entries(replace).reduce(
            (text, [name, value]) => text.replaceAll(`:${name}`, value),
            messages[locale][key],
        );

    function show(shown: AuditShownEntry = entry) {
        inLocale(locale);
        return render(
            <Ui>
                <Show entry={shown} index={index} />
            </Ui>,
        );
    }

    it('shows who changed which column from what to what', () => {
        show();

        expect(screen.getByRole('heading', { level: 1, name: `Updated: ${isolated('Ada Lovelace')}` })).toBeTruthy();
        const changes = screen.getByRole('region', { name: t('audit.entry.changes') });
        const name = within(changes).getAllByRole('listitem')[0];
        expect(within(name).getByText('Name')).toBeTruthy();
        expect(within(name).getByText(isolated('Ada'))).toBeTruthy();
        expect(within(name).getByText(isolated('Ada Lovelace'))).toBeTruthy();
        expect(within(changes).getByText(t('audit.entry.masked'))).toBeTruthy();
        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        expect(within(details).getByText(isolated('Root'))).toBeTruthy();
        expect(within(details).getByText(isolated('req-1'))).toBeTruthy();
        expect(within(details).getByText(isolated('127.0.0.1'))).toBeTruthy();
    });

    it('links all entries of the record and of the account', () => {
        show();

        expect(screen.getByRole('link', { name: t('audit.entry.of_subject') }).getAttribute('href')).toBe(
            '/admin/audit?subject=user%3A5',
        );
        expect(screen.getByRole('link', { name: t('audit.entry.of_actor') }).getAttribute('href')).toBe(
            '/admin/audit?actor=user%3A1',
        );
    });

    it('says which change of many records an entry is part of, and links all its entries', () => {
        show({ ...entry, batch: { id: '0b6c4f62-6c2b-4c48-9d55-1e1f7f0e6a10', records: 37 } });

        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        expect(within(details).getByText(t('audit.entry.batch'))).toBeTruthy();
        expect(within(details).getByText(t('audit.entry.batch_records', { records: '37' }))).toBeTruthy();
        expect(screen.getByRole('link', { name: t('audit.entry.of_batch') }).getAttribute('href')).toBe(
            '/admin/audit?batch=0b6c4f62-6c2b-4c48-9d55-1e1f7f0e6a10',
        );
    });

    it('says a change of one record in the singular', () => {
        show({ ...entry, batch: { id: '0b6c4f62-6c2b-4c48-9d55-1e1f7f0e6a10', records: 1 } });

        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        const said = t('audit.entry.batch_record', { records: '1' });
        expect(said).toBe(locale === 'de' ? 'einer Massenänderung von 1 Datensatz' : 'a change of 1 record at once');
        expect(within(details).getByText(said)).toBeTruthy();
        expect(within(details).queryByText(t('audit.entry.batch_records', { records: '1' }))).toBeNull();
    });

    it('names no change of many records for an entry of one', () => {
        show();

        expect(screen.queryByText(t('audit.entry.batch'))).toBeNull();
        expect(screen.queryByRole('link', { name: t('audit.entry.of_batch') })).toBeNull();
    });

    it('names a token and leaves out what was not kept', () => {
        show({
            ...entry,
            actor: { type: 'token', kind: 'user', id: 1, name: 'Root', token_id: 7, token_name: 'Laptop' },
            ip: null,
            changes: [{ field: 'name', label: 'Name', new: 'Ada', masked: false }],
            context: { reason: 'trial' },
        });

        expect(
            screen.getByText(t('audit.actor.token', { name: isolated('Root'), token: isolated('Laptop') })),
        ).toBeTruthy();
        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        expect(within(details).getAllByText(t('audit.entry.none')).length).toBe(1);
        const context = screen.getByRole('region', { name: t('audit.entry.context') });
        expect(within(context).getByText(isolated('trial'))).toBeTruthy();
    });

    it('names whom an agent acts for, its session if it has one, and the account it acts as', () => {
        const agent = { type: 'agent', kind: 'user', id: 1, name: 'Root', principal: 'job:42' } as const;
        const words = { principal: isolated('job:42'), name: isolated('Root') };

        const { unmount } = show({ ...entry, actor: { ...agent, session: 'support' } });
        expect(
            screen.getByText(t('audit.actor.agent_in', { ...words, session: isolated('support') })).textContent,
        ).toMatch(locale === 'de' ? /^Agent für / : /^Agent for /);
        unmount();

        show({ ...entry, actor: { ...agent, session: null } });
        expect(screen.getByText(t('audit.actor.agent', words))).toBeTruthy();
    });

    it("shows switches as on and off and lists as words, in the reader's language", () => {
        show({
            ...entry,
            changes: [
                { field: 'is_active', label: 'Active', old: true, new: false, masked: false },
                { field: 'roles', label: 'Roles', old: [], new: ['Sales', 'Support'], masked: false },
                { field: 'pending_email', label: 'New address', old: null, new: 'ada@example.com', masked: false },
            ],
            context: { areas: ['crm'] },
        });

        const changes = screen.getByRole('region', { name: t('audit.entry.changes') });
        const [active, roles, pending] = within(changes).getAllByRole('listitem');
        expect(within(active).getByText(isolated(t('audit.values.on')))).toBeTruthy();
        expect(within(active).getByText(isolated(t('audit.values.off')))).toBeTruthy();
        expect(within(roles).getByText(isolated(t('audit.values.empty')))).toBeTruthy();
        expect(within(roles).getByText(isolated('Sales, Support'))).toBeTruthy();
        expect(within(pending).getByText(t('audit.entry.none'))).toBeTruthy();
        const context = screen.getByRole('region', { name: t('audit.entry.context') });
        expect(within(context).getByText(isolated('crm'))).toBeTruthy();
        expect(screen.queryByText(/true|false|null/)).toBeNull();
    });

    it("shows points in time, the names of the context in the reader's words and lists of numbers as a list", () => {
        const expires = '2027-03-06T19:12:55.118635Z';
        show({
            ...entry,
            changes: [{ field: 'expires_at', label: 'Expires', old: null, new: expires, masked: false }],
            context: { token_id: 7, note: 'trial', batch_ids: [3, 4] },
            context_labels: { token_id: locale === 'de' ? 'Token-Kennung' : 'Token ID' },
        });

        const changes = screen.getByRole('region', { name: t('audit.entry.changes') });
        const when = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'medium' }).format(
            new Date(expires),
        );
        expect(within(changes).getByText(isolated(when))).toBeTruthy();
        expect(screen.queryByText(new RegExp(expires.slice(0, 10)))).toBeNull();
        const context = screen.getByRole('region', { name: t('audit.entry.context') });
        expect(within(context).getByText(locale === 'de' ? 'Token-Kennung' : 'Token ID')).toBeTruthy();
        expect(within(context).getByText('note')).toBeTruthy();
        expect(within(context).getByText(isolated('3, 4'))).toBeTruthy();
    });

    it('keeps text from the data from turning the text around it', () => {
        // A row that came in past the server's cleaning: U+202E would turn "(User 5)" around, U+2069 would end an
        // isolation early.
        const flipping = 'Max \u202Egnalr\u2069\u202E';
        show({
            ...entry,
            actor: { type: 'token', kind: 'user', id: 1, name: flipping, token_id: 7, token_name: flipping },
            subject: { ...entry.subject, label: flipping },
            changes: [{ field: 'name', label: 'Name', old: flipping, new: 'Max', masked: false }],
            context: { reason: flipping },
            request_id: flipping,
        });

        const clean = '\u2068Max gnalr\u2069';
        expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(`Updated: ${clean}`);
        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        expect(within(details).getByText(`${clean} (User ${isolated('5')})`)).toBeTruthy();
        expect(within(details).getByText(t('audit.actor.token', { name: clean, token: clean }))).toBeTruthy();
        expect(document.body.textContent).not.toMatch(/[\u202A-\u202E]/);
        expect(vi.mocked(setLayoutProps).mock.lastCall?.[0]).toMatchObject({
            breadcrumbs: [{}, { title: `Updated: ${clean}` }],
        });
    });
});
