export type VideoStatus = 'processing' | 'ready' | 'failed';

export interface VideoAuthor {
    id: number;
    name: string;
}

/** La vidéo telle que le serveur l'envoie (`VideoResource`). */
export interface Video {
    public_id: string;
    caption: string | null;
    status: VideoStatus;
    /** Présent seulement quand le visiteur est l'auteur. */
    failure_reason?: string;
    duration_ms: number | null;
    width: number | null;
    height: number | null;
    author: VideoAuthor;
    stream_url: string;
    poster_url: string;
    created_at: string;
}

/** Une page du fil : la réponse de `GET /feed`. */
export interface FeedPage {
    videos: Video[];
    next_cursor: string | null;
}

/** Props partagées par toutes les pages (`HandleInertiaRequests`). */
export interface SharedProps {
    name: string;
    status: string | null;
    user: { id: number; name: string } | null;
    [key: string]: unknown;
}
