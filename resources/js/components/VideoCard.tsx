import { Link } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import useInView from '../hooks/useInView';
import type { Video } from '../types/video';
import VideoPlayer from './VideoPlayer';

interface Props {
    video: Video;
    index: number;
    activeIndex: number;
    muted: boolean;
    onToggleMute: () => void;
    onActivate: (index: number) => void;
}

/** Un écran du fil : le lecteur (monté seulement pour la vidéo active et ses voisines) et sa légende. */
export default function VideoCard({ video, index, activeIndex, muted, onToggleMute, onActivate }: Props) {
    const card = useRef<HTMLElement>(null);
    const inView = useInView(card, { threshold: 0.6 });

    useEffect(() => {
        if (inView) {
            onActivate(index);
        }
    }, [inView, index, onActivate]);

    const active = index === activeIndex;
    const mounted = Math.abs(index - activeIndex) <= 1;
    const preload = active || index === activeIndex + 1 ? 'auto' : 'metadata';

    return (
        <article ref={card} className="relative h-dvh w-full snap-start snap-always bg-black">
            {mounted ? (
                <VideoPlayer
                    video={video}
                    autoPlay={active}
                    muted={muted}
                    onToggleMute={onToggleMute}
                    preload={preload}
                />
            ) : (
                <img src={video.poster_url} alt="" loading="lazy" className="h-full w-full object-contain" />
            )}

            <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/70 to-transparent p-4 pr-36 text-white">
                <p className="font-medium">{video.author.name}</p>
                {video.caption && <p className="mt-1 text-sm break-words">{video.caption}</p>}
                <Link
                    href={`/videos/${video.public_id}`}
                    className="pointer-events-auto mt-2 inline-block text-xs underline underline-offset-4"
                >
                    Ouvrir la page de la vidéo
                </Link>
            </div>
        </article>
    );
}
