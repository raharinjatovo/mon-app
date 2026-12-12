import { useEffect, useRef, useState } from 'react';

import type { Video } from '../types/video';

interface Props {
    video: Video;
    /** Vrai quand la vidéo doit jouer (visible à l'écran) ; faux : elle est mise en pause. */
    autoPlay: boolean;
    muted: boolean;
    onToggleMute: () => void;
    preload?: 'auto' | 'metadata';
}

/** Le navigateur peut refuser `play()` (réglage de lecture auto) : on ne laisse jamais la promesse sans réponse. */
function play(element: HTMLVideoElement) {
    element.play().catch(() => {
        // Refus ou interruption par un `pause()` : la vidéo reste en pause et le bouton « Lire » permet de réessayer.
    });
}

export default function VideoPlayer({ video, autoPlay, muted, onToggleMute, preload = 'metadata' }: Props) {
    const element = useRef<HTMLVideoElement>(null);
    const [playing, setPlaying] = useState(false);
    const [broken, setBroken] = useState(false);

    useEffect(() => {
        if (element.current) {
            element.current.muted = muted;
        }
    }, [muted]);

    useEffect(() => {
        const current = element.current;
        if (!current) {
            return;
        }

        if (autoPlay) {
            play(current);
        } else {
            current.pause();
        }
    }, [autoPlay]);

    function togglePlay() {
        const current = element.current;
        if (!current) {
            return;
        }

        if (current.paused) {
            play(current);
        } else {
            current.pause();
        }
    }

    return (
        <div className="relative h-full w-full bg-black">
            <video
                ref={element}
                src={video.stream_url}
                poster={video.poster_url}
                preload={preload}
                muted={muted}
                loop
                playsInline
                onPlay={() => setPlaying(true)}
                onPause={() => setPlaying(false)}
                onError={() => setBroken(true)}
                className="h-full w-full object-contain"
            />

            {broken ? (
                <p
                    role="alert"
                    className="absolute inset-0 flex items-center justify-center p-6 text-center text-sm text-white"
                >
                    Impossible de lire cette vidéo.
                </p>
            ) : (
                <>
                    <button
                        type="button"
                        onClick={togglePlay}
                        aria-label={playing ? 'Mettre la vidéo en pause' : 'Lire la vidéo'}
                        className="absolute inset-0 flex items-center justify-center focus-visible:outline-2 focus-visible:-outline-offset-4 focus-visible:outline-white"
                    >
                        {!playing && (
                            <span className="rounded-full bg-black/60 px-5 py-2 text-sm font-medium text-white">
                                Lire
                            </span>
                        )}
                    </button>

                    <button
                        type="button"
                        onClick={onToggleMute}
                        aria-label={muted ? 'Activer le son' : 'Couper le son'}
                        className="absolute right-3 bottom-4 rounded-full bg-black/60 px-4 py-2 text-sm text-white hover:bg-black/80 focus-visible:outline-2 focus-visible:outline-white"
                    >
                        {muted ? 'Son coupé' : 'Son activé'}
                    </button>
                </>
            )}
        </div>
    );
}
