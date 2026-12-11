import { Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import AppHeader from '../../components/AppHeader';
import VideoPlayer from '../../components/VideoPlayer';
import type { Video } from '../../types/video';

interface Props {
    video: Video;
}

const POLL_MS = 3000;

export default function Show({ video }: Props) {
    const [muted, setMuted] = useState(true);

    // Tant que la vidéo est en préparation, on recharge seulement la prop `video` ; on s'arrête au démontage.
    useEffect(() => {
        if (video.status !== 'processing') {
            return;
        }

        let inFlight = false;
        const timer = window.setInterval(() => {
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

                {video.status === 'processing' && (
                    <p role="status" className="rounded-md border border-[#e3e3e0] p-4 text-sm dark:border-[#3E3E3A]">
                        En préparation… La page se met à jour toute seule.
                    </p>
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
