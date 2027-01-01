import { DashboardLayout } from '@/components/DashboardLayout';
import { useTranslate } from '@/lib/translate';

interface Props {
    name: string;
    primaryLocale: 'en' | 'id';
    issnPrint: string | null;
    issnOnline: string | null;
    address: string;
}

export default function Show({ name, primaryLocale, issnPrint, issnOnline, address }: Props) {
    const t = useTranslate();
    const details = [
        [t('Main language of the journal'), primaryLocale === 'id' ? 'Bahasa Indonesia' : 'English'],
        [t('ISSN (print)'), issnPrint ?? '-'],
        [t('ISSN (online)'), issnOnline ?? '-'],
    ];

    return (
        <DashboardLayout title={name}>
            <dl className="space-y-3">
                <div>
                    <dt className="font-medium">{t('Public page')}</dt>
                    <dd>
                        <a href={address} className="link break-all">
                            {address}
                        </a>
                    </dd>
                </div>
                {details.map(([label, value]) => (
                    <div key={label}>
                        <dt className="font-medium">{label}</dt>
                        <dd>{value}</dd>
                    </div>
                ))}
            </dl>
        </DashboardLayout>
    );
}
