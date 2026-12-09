import { Head, Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    title: string;
    children: ReactNode;
}

export default function AuthLayout({ title, children }: Props) {
    return (
        <>
            <Head title={title} />

            <div className="flex min-h-screen items-center justify-center bg-[#FDFDFC] p-6 text-[#1b1b18] dark:bg-[#0a0a0a] dark:text-[#EDEDEC]">
                <main className="w-full max-w-sm rounded-lg bg-white p-8 shadow-[inset_0px_0px_0px_1px_rgba(26,26,0,0.16)] dark:bg-[#161615] dark:shadow-[inset_0px_0px_0px_1px_#fffaed2d]">
                    <Link href="/" className="mb-6 block text-sm text-[#706f6c] hover:underline dark:text-[#A1A09A]">
                        ← Accueil
                    </Link>
                    <h1 className="mb-6 text-xl font-medium">{title}</h1>
                    {children}
                </main>
            </div>
        </>
    );
}
