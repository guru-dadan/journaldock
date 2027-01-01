import { Form, Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { useTranslate } from '@/lib/translate';

interface Shared {
    [key: string]: unknown;
    status: string | null;
    userName: string | null;
}

export function DashboardLayout({ title, children }: { title: string; children: ReactNode }) {
    const { status, userName } = usePage<Shared>().props;
    const t = useTranslate();

    return (
        <>
            <Head title={title} />
            <header className="border-b border-stone-200 bg-white">
                <div className="mx-auto flex max-w-4xl items-center gap-4 px-4 py-4">
                    <Link href="/dashboard" className="mr-auto font-semibold">
                        JournalDock
                    </Link>
                    <span>{userName}</span>
                    <Form action="/logout" method="post">
                        <button type="submit" className="link cursor-pointer">
                            {t('Sign out')}
                        </button>
                    </Form>
                </div>
            </header>
            <main className="mx-auto max-w-4xl px-4 py-10">
                {status && (
                    <p role="status" className="mb-6 rounded bg-green-50 p-3 text-green-900">
                        {status}
                    </p>
                )}
                <h1 className="text-3xl font-semibold">{title}</h1>
                <div className="mt-6">{children}</div>
            </main>
        </>
    );
}
