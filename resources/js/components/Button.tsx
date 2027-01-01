import type { ComponentProps } from 'react';

export const buttonStyle =
    'inline-block cursor-pointer rounded bg-blue-800 px-4 py-2 font-medium text-white hover:bg-blue-900 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-800 disabled:cursor-default disabled:opacity-60';

export function Button(props: ComponentProps<'button'>) {
    return <button type="submit" className={buttonStyle} {...props} />;
}
