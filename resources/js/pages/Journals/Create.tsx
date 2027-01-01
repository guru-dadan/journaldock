import { Form, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { Button } from '@/components/Button';
import { DashboardLayout } from '@/components/DashboardLayout';
import { Field, inputStyle } from '@/components/Field';
import { LanguageOptions } from '@/components/LanguageOptions';
import { useTranslate } from '@/lib/translate';

interface Props {
    /** Whether this is the last step of the setup. */
    first: boolean;
    address: string;
}

/** Suggest an address such as `jurnal-pendidikan` for a name. */
function slugOf(name: string) {
    return name
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .slice(0, 60)
        .replace(/^-+|-+$/g, '');
}

export default function Create({ first, address }: Props) {
    const { locale } = usePage<{ locale: string }>().props;
    const t = useTranslate();
    const [slug, setSlug] = useState('');
    const [edited, setEdited] = useState(false);

    return (
        <DashboardLayout title={first ? t('Your first journal') : t('New journal')}>
            <Form action="/dashboard/journals" method="post" className="max-w-lg">
                {({ errors, processing }) => (
                    <div className="space-y-5">
                        {first && <p className="text-stone-700">{t('Step 3 of 3')}</p>}
                        <Field
                            name="name"
                            label={t('Name of the journal')}
                            required
                            maxLength={255}
                            error={errors.name}
                            onChange={(event) => {
                                if (!edited) setSlug(slugOf(event.target.value));
                            }}
                        />
                        <Field
                            name="slug"
                            label={t('Address')}
                            hint={
                                <>
                                    <span className="break-all">
                                        {address}
                                        {slug}
                                    </span>
                                    <br />
                                    {t('The address cannot be changed later.')}
                                </>
                            }
                            required
                            maxLength={60}
                            autoCapitalize="none"
                            spellCheck={false}
                            value={slug}
                            error={errors.slug}
                            onChange={(event) => {
                                setEdited(event.target.value !== '');
                                setSlug(event.target.value);
                            }}
                        />
                        <div>
                            <label htmlFor="primary_locale" className="font-medium">
                                {t('Main language of the journal')}
                            </label>
                            <select
                                id="primary_locale"
                                name="primary_locale"
                                defaultValue={locale}
                                className={inputStyle}
                            >
                                <LanguageOptions />
                            </select>
                        </div>
                        <Field
                            name="issn_print"
                            label={t('ISSN (print)')}
                            hint={t('Optional. For example 2049-3630.')}
                            error={errors.issn_print}
                        />
                        <Field
                            name="issn_online"
                            label={t('ISSN (online)')}
                            hint={t('Optional. For example 2049-3630.')}
                            error={errors.issn_online}
                        />
                        <Button disabled={processing}>{t('Create journal')}</Button>
                    </div>
                )}
            </Form>
        </DashboardLayout>
    );
}
