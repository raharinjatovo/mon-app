import { Link, usePage } from '@inertiajs/react';

import type { SharedProps } from '../types/video';

interface Props {
    /** Posé par-dessus le contenu (le fil plein écran) au lieu de le précéder. */
    overlay?: boolean;
}

const linkClass =
    'rounded-md px-3 py-1.5 text-sm hover:underline focus-visible:outline-2 focus-visible:outline-current';

export default function AppHeader({ overlay = false }: Props) {
    const { name, user } = usePage<SharedProps>().props;

    const frame = overlay
        ? 'absolute inset-x-0 top-0 z-10 bg-gradient-to-b from-black/60 to-transparent text-white'
        : 'border-b border-[#e3e3e0] dark:border-[#3E3E3A]';

    return (
        <header className={`flex items-center justify-between gap-2 px-4 py-3 ${frame}`}>
            <Link href="/" className="font-medium">
                {name}
            </Link>

            <nav aria-label="Navigation principale" className="flex items-center gap-1">
                {user ? (
                    <>
                        <Link href="/videos/create" className={linkClass}>
                            Publier une vidéo
                        </Link>
                        <Link href="/logout" method="post" as="button" className={linkClass}>
                            Se déconnecter
                        </Link>
                    </>
                ) : (
                    <>
                        <Link href="/login" className={linkClass}>
                            Se connecter
                        </Link>
                        <Link href="/register" className={linkClass}>
                            Créer un compte
                        </Link>
                    </>
                )}
            </nav>
        </header>
    );
}
