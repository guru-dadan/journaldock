import { Head, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    title: string;
    intro?: string;
    step?: string;
    children: ReactNode;
}

/** A page with one form, for visitors who are not signed in yet. */
export function CardLayout({ title, intro, step, children }: Props) {
    const { status } = usePage<{ status: string | null }>().props;

    return (
        <main className="mx-auto max-w-lg px-4 py-12">
            <Head title={title} />
            <p className="flex items-center gap-2 font-semibold">
                <img src="/logo.svg" alt="" width="32" height="32" />
                JournalDock
            </p>
            <div className="mt-4 rounded-lg border border-stone-200 bg-white p-6">
                {step && <p className="text-sm text-stone-700">{step}</p>}
                <h1 className="text-2xl font-semibold">{title}</h1>
                {intro && <p className="mt-2 text-stone-700">{intro}</p>}
                {status && (
                    <p role="status" className="mt-4 rounded bg-green-50 p-3 text-green-900">
                        {status}
                    </p>
                )}
                <div className="mt-6">{children}</div>
            </div>
        </main>
    );
}
