import { useCallback, useEffect, useRef, useState } from 'react';

import type { FeedPage, Video } from '../types/video';

interface CursorFeed {
    videos: Video[];
    loadMore: () => void;
    retry: () => void;
    hasMore: boolean;
    loading: boolean;
    failed: boolean;
}

/** Charge le fil page par page : un seul appel à la fois, sans doublon, sans boucle après un échec. */
export default function useCursorFeed(initial: Video[], initialCursor: string | null, endpoint: string): CursorFeed {
    const [videos, setVideos] = useState(initial);
    const [hasMore, setHasMore] = useState(initialCursor !== null);
    const [loading, setLoading] = useState(false);
    const [failed, setFailed] = useState(false);

    const cursor = useRef(initialCursor);
    const busy = useRef(false);
    const broken = useRef(false);
    const controller = useRef<AbortController | null>(null);

    useEffect(() => () => controller.current?.abort(), []);

    const fetchNext = useCallback(async () => {
        if (busy.current || broken.current || cursor.current === null) {
            return;
        }

        busy.current = true;
        setLoading(true);
        controller.current = new AbortController();

        try {
            const response = await fetch(`${endpoint}?cursor=${encodeURIComponent(cursor.current)}`, {
                headers: { Accept: 'application/json' },
                credentials: 'same-origin',
                signal: controller.current.signal,
            });
            if (!response.ok) {
                throw new Error(`HTTP ${response.status}`);
            }

            const page = (await response.json()) as FeedPage;
            if (!Array.isArray(page.videos)) {
                throw new Error('Réponse inattendue');
            }

            cursor.current = page.next_cursor;
            setHasMore(page.next_cursor !== null);
            setVideos((current) => {
                const known = new Set(current.map((video) => video.public_id));
                return [...current, ...page.videos.filter((video) => !known.has(video.public_id))];
            });
        } catch (error) {
            if (!(error instanceof DOMException && error.name === 'AbortError')) {
                broken.current = true;
                setFailed(true);
            }
        } finally {
            busy.current = false;
            setLoading(false);
        }
    }, [endpoint]);

    const retry = useCallback(() => {
        broken.current = false;
        setFailed(false);
        void fetchNext();
    }, [fetchNext]);

    const loadMore = useCallback(() => {
        void fetchNext();
    }, [fetchNext]);

    return { videos, loadMore, retry, hasMore, loading, failed };
}
