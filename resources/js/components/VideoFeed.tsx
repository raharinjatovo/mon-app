import { useCallback, useEffect, useState } from 'react';

import type { Video } from '../types/video';
import VideoCard from './VideoCard';

interface Props {
    videos: Video[];
    loadMore: () => void;
    hasMore: boolean;
    loading?: boolean;
    failed?: boolean;
    onRetry?: () => void;
}

/** Combien de vidéos avant la fin on demande la page suivante. */
const LOAD_AHEAD = 3;

/** Le fil vertical : une vidéo par écran, aimantation, son partagé par toutes les vidéos. */
export default function VideoFeed({ videos, loadMore, hasMore, loading = false, failed = false, onRetry }: Props) {
    const [activeIndex, setActiveIndex] = useState(0);
    const [muted, setMuted] = useState(true);

    const toggleMute = useCallback(() => setMuted((current) => !current), []);

    useEffect(() => {
        if (hasMore && activeIndex >= videos.length - LOAD_AHEAD) {
            loadMore();
        }
    }, [activeIndex, videos.length, hasMore, loadMore]);

    return (
        <section
            aria-label="Fil de vidéos"
            tabIndex={0}
            className="h-dvh snap-y snap-mandatory overflow-y-scroll overscroll-y-contain bg-black [scrollbar-width:none] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-white [&::-webkit-scrollbar]:hidden"
        >
            {videos.map((video, index) => (
                <VideoCard
                    key={video.public_id}
                    video={video}
                    index={index}
                    activeIndex={activeIndex}
                    muted={muted}
                    onToggleMute={toggleMute}
                    onActivate={setActiveIndex}
                />
            ))}

            <div
                role="status"
                className="flex h-dvh snap-start flex-col items-center justify-center gap-4 p-6 text-center text-white"
            >
                {failed ? (
                    <>
                        <p>Impossible de charger la suite des vidéos.</p>
                        <button
                            type="button"
                            onClick={onRetry}
                            className="rounded-md bg-white px-4 py-2 text-sm font-medium text-black"
                        >
                            Réessayer
                        </button>
                    </>
                ) : loading || hasMore ? (
                    <p>Chargement…</p>
                ) : (
                    <p>Tu as tout vu pour le moment.</p>
                )}
            </div>
        </section>
    );
}
