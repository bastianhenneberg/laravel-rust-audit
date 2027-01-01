import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';

import { type AuditQuery, type AuditShownEntry } from '@/wayfinder/pages';

import Index from '../../pages/vendor/audit/Index';
import { isolated, moment } from '../../vendor/audit/format';
import { type MessageKey, messages } from '../../vendor/audit/i18n';
import { entry, index, inLocale, Ui } from '../ui';

const query: AuditQuery = { actor: null, subject: null, action: null, batch: null, from: null, to: null };

describe.each(['de', 'en'])('Index (%s)', (locale) => {
    const t = (key: MessageKey, replace: Record<string, string> = {}) =>
        Object.entries(replace).reduce(
            (text, [name, value]) => text.replaceAll(`:${name}`, value),
            messages[locale][key],
        );

    function show(props: {
        entries?: AuditShownEntry[];
        pages?: { previous: string | null; next: string | null };
        query?: AuditQuery;
    }) {
        inLocale(locale);
        render(
            <Ui>
                <Index
                    entries={props.entries ?? [entry]}
                    pages={props.pages ?? { previous: null, next: null }}
                    query={props.query ?? query}
                    actions={[{ value: 'updated', label: 'Updated' }]}
                    index={index}
                />
            </Ui>,
        );
    }

    // `wrap-anywhere` alone let the table squeeze a name down to a letter's width while the changes took the room, and
    // without it a long address pushed the table past the edge of a phone.
    it('breaks a long name rather than widen the table, and keeps a width for ordinary ones', () => {
        show({});

        const table = screen.getByRole('table', { name: t('audit.title') });
        const record = within(table).getByRole('link', { name: /Ada Lovelace/ });
        const actor = within(table).getByRole('link', { name: isolated('Root') }).parentElement;
        for (const cell of [record, actor]) {
            expect(cell?.className).toContain('min-w-36');
            expect(cell?.className).toContain('wrap-anywhere');
        }
    });

    it('keeps the date in one piece on a phone, with a link to the entry and without one', () => {
        show({ entries: [entry, { ...entry, id: 13, href: null }] });

        const [linked, plain] = within(screen.getByRole('table')).getAllByText(moment(locale, entry.occurred_at));
        expect(linked.parentElement?.className).toContain('min-w-24');
        expect(plain.className).toContain('min-w-24');
    });

    it('lists each entry with links to it, its record and its actor', () => {
        show({});

        expect(screen.getByRole('heading', { level: 1, name: t('audit.title') })).toBeTruthy();
        const table = screen.getByRole('table', { name: t('audit.title') });
        expect(within(table).getByText('Updated')).toBeTruthy();
        // A phone leaves the columns of the action and the actor out and names both with the record instead.
        expect(within(table).getByText('· Updated', { exact: false }).className).toBe('sm:hidden');
        expect(within(table).getByText(t('audit.actor.by', { actor: isolated('Root') })).className).toContain(
            'sm:hidden',
        );
        expect(within(table).getByText('Name, Password')).toBeTruthy();
        const when = within(table).getAllByRole('link')[0];
        expect(when.getAttribute('href')).toBe('/admin/audit/12');
        expect(
            within(table)
                .getByRole('link', { name: /Ada Lovelace/ })
                .getAttribute('href'),
        ).toBe('/admin/audit?subject=user%3A5');
        expect(
            within(table)
                .getByRole('link', { name: isolated('Root') })
                .getAttribute('href'),
        ).toBe('/admin/audit?actor=user%3A1');
        expect(screen.getByLabelText(t('audit.filters.action'))).toBeTruthy();
        expect(screen.getByLabelText(t('audit.filters.from'))).toBeTruthy();
        expect(screen.queryByRole('navigation', { name: t('audit.pages.label') })).toBeNull();
    });

    it('names who is no account without a link', () => {
        show({
            entries: [
                { ...entry, id: 1, actor: { type: 'guest' }, actor_reference: null },
                { ...entry, id: 2, actor: { type: 'system' }, actor_reference: null },
                { ...entry, id: 3, actor: { type: 'console', command: 'audit:disable' }, actor_reference: null },
                { ...entry, id: 4, actor: { type: 'console', command: null }, actor_reference: null },
                { ...entry, id: 5, actor: { type: 'schedule', task: 'reports.send' }, actor_reference: null },
            ],
        });

        for (const name of [
            t('audit.actor.guest'),
            t('audit.actor.system'),
            t('audit.actor.console_command', { command: isolated('audit:disable') }),
            t('audit.actor.console'),
            t('audit.actor.schedule', { task: isolated('reports.send') }),
        ]) {
            expect(screen.getByText(name).closest('a')).toBeNull();
        }
    });

    it('shows a chosen record as a filter to take away again', () => {
        show({ query: { ...query, subject: 'user:5', action: 'updated' } });

        const label = t('audit.filters.subject', { subject: isolated('Ada Lovelace (User)') });
        expect(screen.getByText(label)).toBeTruthy();
        expect(
            screen.getByRole('link', { name: t('audit.filters.remove', { filter: label }) }).getAttribute('href'),
        ).toBe('/admin/audit?action=updated');
    });

    it('shows a chosen change of many records as a filter to take away again', () => {
        show({ query: { ...query, batch: '0b6c4f62-6c2b-4c48-9d55-1e1f7f0e6a10', action: 'deleted' } });

        const label = t('audit.filters.batch');
        expect(screen.getByText(label)).toBeTruthy();
        expect(
            screen.getByRole('link', { name: t('audit.filters.remove', { filter: label }) }).getAttribute('href'),
        ).toBe('/admin/audit?action=deleted');
    });

    it('links the pages before and after', () => {
        show({ pages: { previous: null, next: '/admin/audit?cursor=abc' } });

        const pages = screen.getByRole('navigation', { name: t('audit.pages.label') });
        expect(
            within(pages)
                .getByRole('button', { name: t('audit.pages.previous') })
                .hasAttribute('disabled'),
        ).toBe(true);
        expect(
            within(pages)
                .getByRole('link', { name: t('audit.pages.next') })
                .getAttribute('href'),
        ).toBe('/admin/audit?cursor=abc');
    });

    it('says when there are no entries', () => {
        show({ entries: [] });

        expect(screen.getByText(t('audit.empty'))).toBeTruthy();
    });
});
