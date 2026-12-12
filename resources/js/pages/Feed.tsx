import { Head, Link } from '@inertiajs/react';

import AppHeader from '../components/AppHeader';
import VideoFeed from '../components/VideoFeed';
import useCursorFeed from '../hooks/useCursorFeed';
import type { Video } from '../types/video';

interface Props {
    videos: Video[];
    next_cursor: string | null;
}

export default function Feed({ videos: initialVideos, next_cursor }: Props) {
    const { videos, loadMore, retry, hasMore, loading, failed } = useCursorFeed(initialVideos, next_cursor, '/feed');

    return (
        <>
            <Head title="Fil" />

            <div className="relative h-dvh bg-black text-white">
                <AppHeader overlay />

                {videos.length === 0 ? (
                    <main className="flex h-full flex-col items-center justify-center gap-4 p-6 text-center">
                        <h1 className="text-xl font-medium">Aucune vidéo pour le moment</h1>
                        <p className="text-sm text-white/70">Sois le premier à en publier une.</p>
                        <Link
                            href="/videos/create"
                            className="rounded-md bg-white px-4 py-2 text-sm font-medium text-black"
                        >
                            Publier une vidéo
                        </Link>
                    </main>
                ) : (
                    <main className="h-full">
                        <h1 className="sr-only">Fil de vidéos</h1>
                        <VideoFeed
                            videos={videos}
                            loadMore={loadMore}
                            hasMore={hasMore}
                            loading={loading}
                            failed={failed}
                            onRetry={retry}
                        />
                    </main>
                )}
            </div>
        </>
    );
}
