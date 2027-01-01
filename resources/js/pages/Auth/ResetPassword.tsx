import { Form } from '@inertiajs/react';
import { Button } from '@/components/Button';
import { CardLayout } from '@/components/CardLayout';
import { Field } from '@/components/Field';
import { NewPassword } from '@/components/NewPassword';
import { useTranslate } from '@/lib/translate';

export default function ResetPassword({ email }: { email: string }) {
    const t = useTranslate();

    return (
        <CardLayout title={t('Choose a new password')}>
            <Form action="/password" method="put">
                {({ errors, processing }) => (
                    <div className="space-y-5">
                        <Field name="email" label={t('Email')} defaultValue={email} autoComplete="username" readOnly />
                        <NewPassword error={errors.password} />
                        <Button disabled={processing}>{t('Save')}</Button>
                    </div>
                )}
            </Form>
        </CardLayout>
    );
}
