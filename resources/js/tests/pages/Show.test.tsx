import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';

import Show from '../../pages/vendor/audit/Show';
import { type MessageKey, messages } from '../../vendor/audit/i18n';
import { type AuditShownEntry } from '../../vendor/audit/types';
import { entry, index, inLocale, Ui } from '../ui';

describe.each(['de', 'en'])('Show (%s)', (locale) => {
    const t = (key: MessageKey, replace: Record<string, string> = {}) =>
        Object.entries(replace).reduce(
            (text, [name, value]) => text.replaceAll(`:${name}`, value),
            messages[locale][key],
        );

    function show(shown: AuditShownEntry = entry) {
        inLocale(locale);
        render(
            <Ui>
                <Show entry={shown} index={index} />
            </Ui>,
        );
    }

    it('shows who changed which column from what to what', () => {
        show();

        expect(screen.getByRole('heading', { level: 1, name: 'Updated: Ada Lovelace' })).toBeTruthy();
        const changes = screen.getByRole('region', { name: t('audit.entry.changes') });
        const name = within(changes).getAllByRole('listitem')[0];
        expect(within(name).getByText('Name')).toBeTruthy();
        expect(within(name).getByText('Ada')).toBeTruthy();
        expect(within(name).getByText('Ada Lovelace')).toBeTruthy();
        expect(within(changes).getByText(t('audit.entry.masked'))).toBeTruthy();
        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        expect(within(details).getByText('Root')).toBeTruthy();
        expect(within(details).getByText('req-1')).toBeTruthy();
        expect(within(details).getByText('127.0.0.1')).toBeTruthy();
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

    it('names a token and leaves out what was not kept', () => {
        show({
            ...entry,
            actor: { type: 'token', kind: 'user', id: 1, name: 'Root', token_id: 7, token_name: 'Laptop' },
            ip: null,
            changes: [{ field: 'name', label: 'Name', new: 'Ada', masked: false }],
            context: { reason: 'trial' },
        });

        expect(screen.getByText(t('audit.actor.token', { name: 'Root', token: 'Laptop' }))).toBeTruthy();
        const details = screen.getByRole('region', { name: t('audit.entry.details') });
        expect(within(details).getAllByText(t('audit.entry.none')).length).toBe(1);
        const context = screen.getByRole('region', { name: t('audit.entry.context') });
        expect(within(context).getByText('trial')).toBeTruthy();
    });
});
