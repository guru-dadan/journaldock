import { Form } from '@inertiajs/react';
import { Button } from '@/components/Button';
import { CardLayout } from '@/components/CardLayout';
import { Field } from '@/components/Field';
import { NewPassword } from '@/components/NewPassword';
import { useTranslate } from '@/lib/translate';

export default function Admin() {
    const t = useTranslate();

    return (
        <CardLayout
            title={t('Create your account')}
            intro={t('This account manages JournalDock and all of its journals.')}
            step={t('Step 2 of 3')}
        >
            <Form action="/setup/admin" method="post">
                {({ errors, processing }) => (
                    <div className="space-y-5">
                        <Field name="name" label={t('Name')} autoComplete="name" required error={errors.name} />
                        <Field
                            name="email"
                            type="email"
                            label={t('Email')}
                            autoComplete="username"
                            required
                            error={errors.email}
                        />
                        <NewPassword error={errors.password} />
                        <Button disabled={processing}>{t('Continue')}</Button>
                    </div>
                )}
            </Form>
        </CardLayout>
    );
}
