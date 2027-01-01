import type { ComponentProps, ReactNode } from 'react';

interface FieldProps extends ComponentProps<'input'> {
    name: string;
    label: string;
    hint?: ReactNode;
    error?: string;
}

export const inputStyle =
    'mt-1 block w-full rounded border border-stone-500 bg-white px-3 py-2 focus:outline-2 focus:outline-offset-1 focus:outline-blue-800 aria-invalid:border-red-700 read-only:bg-stone-100';

/** A labelled input whose hint and error are read out by screen readers. */
export function Field({ name, label, hint, error, ...input }: FieldProps) {
    const described = [hint ? `${name}-hint` : '', error ? `${name}-error` : ''].filter(Boolean).join(' ');

    return (
        <div>
            <label htmlFor={name} className="font-medium">
                {label}
            </label>
            <input
                id={name}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={described || undefined}
                className={inputStyle}
                {...input}
            />
            {hint && (
                <p id={`${name}-hint`} className="mt-1 text-sm text-stone-700">
                    {hint}
                </p>
            )}
            {error && (
                <p id={`${name}-error`} role="alert" className="mt-1 text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}
