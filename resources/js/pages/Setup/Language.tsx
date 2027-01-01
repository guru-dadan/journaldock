import { Form, usePage } from '@inertiajs/react';
import { Button } from '@/components/Button';
import { CardLayout } from '@/components/CardLayout';
import { inputStyle } from '@/components/Field';
import { LanguageOptions } from '@/components/LanguageOptions';
import { useTranslate } from '@/lib/translate';

export default function Language() {
    const { locale } = usePage<{ locale: string }>().props;
    const t = useTranslate();

    return (
        <CardLayout title={t('Welcome to JournalDock')} step={t('Step 1 of 3')}>
            <Form action="/setup" method="put">
                {({ processing }) => (
                    <div className="space-y-5">
                        <div>
                            <label htmlFor="locale" className="font-medium">
                                {t('Language')}
                            </label>
                            <select id="locale" name="locale" defaultValue={locale} className={inputStyle}>
                                <LanguageOptions />
                            </select>
                        </div>
                        <Button disabled={processing}>{t('Continue')}</Button>
                    </div>
                )}
            </Form>
        </CardLayout>
    );
}
