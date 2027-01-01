import { CardLayout } from '@/components/CardLayout';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <CardLayout title={String(error.status)}>
            <p>{error.message}</p>
            <p className="mt-4">
                <a href="/" className="link">
                    JournalDock
                </a>
            </p>
        </CardLayout>
    );
}
