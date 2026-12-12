import { Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import AppHeader from '../../components/AppHeader';
import VideoPlayer from '../../components/VideoPlayer';
import type { Video } from '../../types/video';

interface Props {
    video: Video;
}

const POLL_MS = 3000;
// Au-delà de 5 minutes, on arrête de solliciter le serveur : la préparation a sans doute un souci.
const POLL_LIMIT_MS = 5 * 60 * 1000;

export default function Show({ video }: Props) {
    const [muted, setMuted] = useState(true);
    const [gaveUp, setGaveUp] = useState(false);

    // Tant que la vidéo est en préparation, on recharge seulement la prop `video` ; on s'arrête au démontage
    // et après POLL_LIMIT_MS (la personne peut alors recharger la page elle-même).
    useEffect(() => {
        if (video.status !== 'processing') {
            return;
        }

        const startedAt = Date.now();
        let inFlight = false;
        const timer = window.setInterval(() => {
            if (Date.now() - startedAt >= POLL_LIMIT_MS) {
                window.clearInterval(timer);
                setGaveUp(true);
                return;
            }
            if (inFlight) {
                return;
            }
            router.reload({
                only: ['video'],
                onStart: () => {
                    inFlight = true;
                },
                // Une erreur pendant l'attente (404, 5xx, réseau) ne doit ni ouvrir la fenêtre d'erreur d'Inertia
                // ni arrêter le sondage : on l'ignore et on réessaie au tick suivant.
                onHttpException: () => {
                    inFlight = false;
                    return false;
                },
                onNetworkError: () => {
                    inFlight = false;
                    return false;
                },
                onError: () => {
                    inFlight = false;
                },
                onCancel: () => {
                    inFlight = false;
                },
                onFinish: () => {
                    inFlight = false;
                },
            });
        }, POLL_MS);

        return () => window.clearInterval(timer);
    }, [video.status]);

    const ratio = video.width && video.height ? `${video.width} / ${video.height}` : '9 / 16';
    const date = new Date(video.created_at).toLocaleDateString('fr-FR', { dateStyle: 'long' });

    return (
        <div className="min-h-screen bg-[#FDFDFC] text-[#1b1b18] dark:bg-[#0a0a0a] dark:text-[#EDEDEC]">
            <AppHeader />

            <main className="mx-auto flex w-full max-w-md flex-col gap-4 p-6">
                <h1 className="text-xl font-medium break-words">{video.caption ?? `Vidéo de ${video.author.name}`}</h1>

                {video.status === 'processing' && !gaveUp && (
                    <p role="status" className="rounded-md border border-[#e3e3e0] p-4 text-sm dark:border-[#3E3E3A]">
                        En préparation… La page se met à jour toute seule.
                    </p>
                )}

                {video.status === 'processing' && gaveUp && (
                    <div role="status" className="rounded-md border border-[#e3e3e0] p-4 text-sm dark:border-[#3E3E3A]">
                        <p>La préparation prend plus de temps que prévu. La page ne se met plus à jour toute seule.</p>
                        <button
                            type="button"
                            onClick={() => window.location.reload()}
                            className="mt-2 inline-block underline underline-offset-4"
                        >
                            Recharger la page
                        </button>
                    </div>
                )}

                {video.status === 'failed' && (
                    <div role="alert" className="rounded-md border border-red-600 p-4 text-sm">
                        <p>Le traitement de cette vidéo a échoué.</p>
                        {video.failure_reason && (
                            <p className="mt-1 text-[#706f6c] dark:text-[#A1A09A]">Raison : {video.failure_reason}</p>
                        )}
                        <Link href="/videos/create" className="mt-2 inline-block underline underline-offset-4">
                            Publier une autre vidéo
                        </Link>
                    </div>
                )}

                {video.status === 'ready' && (
                    <div
                        className="mx-auto max-h-[75dvh] w-full overflow-hidden rounded-lg"
                        style={{ aspectRatio: ratio }}
                    >
                        <VideoPlayer
                            video={video}
                            autoPlay
                            muted={muted}
                            onToggleMute={() => setMuted((current) => !current)}
                            preload="auto"
                        />
                    </div>
                )}

                <p className="text-sm text-[#706f6c] dark:text-[#A1A09A]">
                    {video.author.name} · {date}
                </p>
            </main>
        </div>
    );
}
