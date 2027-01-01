import { Form } from '@inertiajs/react';
import { Button } from '@/components/Button';
import { CardLayout } from '@/components/CardLayout';
import { Field } from '@/components/Field';
import { useTranslate } from '@/lib/translate';

export default function Login() {
    const t = useTranslate();

    return (
        <CardLayout title={t('Sign in')}>
            <Form action="/login" method="post" resetOnError={['password']}>
                {({ errors, processing }) => (
                    <div className="space-y-5">
                        <Field
                            name="email"
                            type="email"
                            label={t('Email')}
                            autoComplete="username"
                            required
                            error={errors.email}
                        />
                        <Field
                            name="password"
                            type="password"
                            label={t('Password')}
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                        <label className="flex items-center gap-2">
                            <input type="checkbox" name="remember" value="true" className="size-4" />
                            {t('Keep me signed in')}
                        </label>
                        <Button disabled={processing}>{t('Sign in')}</Button>
                        <p className="text-sm text-stone-700">
                            {t('Forgot your password? Ask the person who runs JournalDock for a link to change it.')}
                        </p>
                    </div>
                )}
            </Form>
        </CardLayout>
    );
}
