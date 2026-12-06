// Times, values and links in the reader's language.

export function moment(locale: string, iso: string): string {
    return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'medium' }).format(new Date(iso));
}

/** A column's value as text: texts as they are, everything else as JSON. */
export function shown(value: unknown): string {
    return typeof value === 'string' ? value : JSON.stringify(value);
}

/** `href` with `query`, leaving out what is empty. */
export function withQuery(href: string, query: Record<string, string | number | null | undefined>): string {
    const search = new URLSearchParams(
        Object.entries(query).flatMap(([name, value]) =>
            value === null || value === undefined ? [] : [[name, String(value)]],
        ),
    ).toString();

    return search ? `${href}?${search}` : href;
}
