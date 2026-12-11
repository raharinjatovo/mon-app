import { Head, Link } from '@inertiajs/react';

interface Props {
    name: string;
}

export default function Dashboard({ name }: Props) {
    return (
        <>
            <Head title="Dashboard" />

            <div className="min-h-screen bg-[#FDFDFC] text-[#1b1b18] dark:bg-[#0a0a0a] dark:text-[#EDEDEC]">
                <header className="flex items-center justify-between border-b border-[#e3e3e0] px-6 py-4 dark:border-[#3E3E3A]">
                    <span className="font-medium">Dashboard</span>
                    <Link
                        href="/logout"
                        method="post"
                        as="button"
                        className="rounded-md border border-[#e3e3e0] px-3 py-1.5 text-sm hover:border-[#1b1b18] dark:border-[#3E3E3A] dark:hover:border-[#EDEDEC]"
                    >
                        Se déconnecter
                    </Link>
                </header>

                <main className="p-6">
                    <h1 className="text-2xl font-medium">Bonjour, {name}</h1>
                    <p className="mt-2 text-[#706f6c] dark:text-[#A1A09A]">Tu es connecté.</p>

                    <nav aria-label="Vidéos" className="mt-6 flex gap-3">
                        <Link
                            href="/videos/create"
                            className="rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white dark:bg-[#EDEDEC] dark:text-[#1b1b18]"
                        >
                            Publier une vidéo
                        </Link>
                        <Link
                            href="/"
                            className="rounded-md border border-[#e3e3e0] px-4 py-2 text-sm hover:border-[#1b1b18] dark:border-[#3E3E3A] dark:hover:border-[#EDEDEC]"
                        >
                            Voir le fil
                        </Link>
                    </nav>
                </main>
            </div>
        </>
    );
}
