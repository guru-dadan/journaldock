import { Field } from '@/components/Field';
import { useTranslate } from '@/lib/translate';

export function NewPassword({ error }: { error?: string }) {
    const t = useTranslate();

    return (
        <>
            <Field
                name="password"
                type="password"
                label={t('Password')}
                hint={t('At least 8 characters.')}
                autoComplete="new-password"
                required
                error={error}
            />
            <Field
                name="password_confirmation"
                type="password"
                label={t('Repeat the password')}
                autoComplete="new-password"
                required
            />
        </>
    );
}
