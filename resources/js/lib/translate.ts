import { usePage } from '@inertiajs/react';
import indonesian from '../../../lang/id.json';

const translations: Record<string, Record<string, unknown> | undefined> = { id: indonesian };

/** Returns a function that translates an English text into the language of the page. */
export function useTranslate() {
    const { locale } = usePage<{ locale: string }>().props;

    return (text: string) => {
        const translation = translations[locale]?.[text];

        return typeof translation === 'string' ? translation : text;
    };
}
