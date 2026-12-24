import { usePage } from '@inertiajs/react';
import { renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import { messages, useTranslation } from '../vendor/audit/i18n';

// The package writes American English: a British spelling among its texts is a slip.
const BRITISH =
    /\b\w*(recognis|organis|authoris|normalis|colour|behaviour|favour|neighbour|licence|cancell(ed|ing)|labell(ed|ing)|centre)\w*/i;

function translationIn(locale: string, translations = {}) {
    vi.mocked(usePage).mockReturnValue({ props: { locale, translations } } as unknown as ReturnType<typeof usePage>);

    return renderHook(() => useTranslation()).result.current;
}

describe('the English texts', () => {
    it('use American spelling', () => {
        const british = Object.entries(messages.en).filter(([, text]) => BRITISH.test(text));

        expect(british).toEqual([]);
    });
});

describe('the translation', () => {
    it('takes the language of a locale written the way of Laravel or of BCP 47', () => {
        expect(translationIn('de_DE').locale).toBe('de');
        expect(translationIn('de-AT').locale).toBe('de');
        expect(translationIn('').locale).toBe('en');
    });

    it('falls back to English for a language that is a name of every object', () => {
        for (const locale of ['constructor', '__proto__', 'toString']) {
            expect(translationIn(locale).t('audit.actor.token', { name: 'Ada', token: 'CI' })).toBe(
                'Ada with token “CI”',
            );
        }
    });

    it("takes the application's wording, shared by whole keys or by groups", () => {
        for (const translations of [{ 'audit.actor.token': 'Ours' }, { audit: { actor: { token: 'Ours' } } }]) {
            expect(translationIn('en', translations).t('audit.actor.token')).toBe('Ours');
        }
    });

    it('replaces each placeholder by its whole name', () => {
        const { t } = translationIn('en', { audit: { actor: { token: ':name with :token, :tokens so far' } } });

        expect(t('audit.actor.token', { name: 'Ada', token: 'CI', tokens: 2 })).toBe('Ada with CI, 2 so far');
        expect(t('audit.actor.token', { name: 'Ada', tokens: 2 })).toBe('Ada with :token, 2 so far');
    });

    it('replaces only the placeholders it is given', () => {
        const { t } = translationIn('en', { audit: { actor: { token: ':name with :constructor' } } });

        expect(t('audit.actor.token', { name: 'Ada' })).toBe('Ada with :constructor');
    });
});
