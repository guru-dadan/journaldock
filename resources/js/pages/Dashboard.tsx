import { Link } from '@inertiajs/react';
import { buttonStyle } from '@/components/Button';
import { DashboardLayout } from '@/components/DashboardLayout';
import { useTranslate } from '@/lib/translate';

interface Props {
    journals: { name: string; slug: string }[];
    canCreate: boolean;
}

export default function Dashboard({ journals, canCreate }: Props) {
    const t = useTranslate();

    return (
        <DashboardLayout title={t('Your journals')}>
            {journals.length === 0 ? (
                <p>{canCreate ? t('Create the first journal to begin.') : t('You have no role in a journal yet.')}</p>
            ) : (
                <ul className="divide-y divide-stone-200 rounded-lg border border-stone-200 bg-white">
                    {journals.map((journal) => (
                        <li key={journal.slug} className="p-4">
                            <Link href={`/dashboard/journals/${journal.slug}`} className="link">
                                {journal.name}
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
            {canCreate && (
                <p className="mt-6">
                    <Link href="/dashboard/journals/create" className={buttonStyle}>
                        {t('New journal')}
                    </Link>
                </p>
            )}
        </DashboardLayout>
    );
}
