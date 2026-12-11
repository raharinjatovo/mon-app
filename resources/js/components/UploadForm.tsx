import { useForm } from '@inertiajs/react';
import type { ChangeEvent, FormEvent } from 'react';
import { useRef, useState } from 'react';

/** Même limite que le serveur : 15 360 Ko (15 Mo). */
const MAX_BYTES = 15360 * 1024;
const MAX_CAPTION = 300;

export default function UploadForm() {
    const input = useRef<HTMLInputElement>(null);
    const [fileError, setFileError] = useState<string | null>(null);
    const [requestError, setRequestError] = useState<string | null>(null);
    const form = useForm<{ video: File | null; caption: string }>({ video: null, caption: '' });

    function chooseFile(event: ChangeEvent<HTMLInputElement>) {
        const file = event.target.files?.[0] ?? null;
        setRequestError(null);

        if (file && file.size > MAX_BYTES) {
            setFileError(
                `Ce fichier fait ${(file.size / 1024 / 1024).toFixed(1)} Mo : la limite est de 15 Mo. Choisis une vidéo plus légère.`,
            );
            form.setData('video', null);
            event.target.value = '';
            return;
        }

        setFileError(null);
        form.clearErrors('video');
        form.setData('video', file);
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        setRequestError(null);

        form.post('/videos', {
            forceFormData: true,
            // Une erreur qui n'est pas une validation (413, 429, 500…) : on l'explique ici plutôt que dans une fenêtre brute.
            onHttpException: (response) => {
                setRequestError(describeStatus(response.status));
                return false;
            },
            onNetworkError: () => {
                setRequestError('La connexion a été perdue pendant l’envoi. Vérifie ton réseau et réessaie.');
                return false;
            },
        });
    }

    const error = fileError ?? form.errors.video;
    const progress = form.progress?.percentage ?? 0;

    return (
        <form onSubmit={submit} className="flex flex-col gap-4">
            <label className="flex flex-col gap-1 text-sm">
                <span>Vidéo (MP4 ou MOV, 15 Mo maximum)</span>
                <input
                    ref={input}
                    type="file"
                    name="video"
                    accept="video/mp4,video/quicktime"
                    onChange={chooseFile}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? 'video-error' : undefined}
                    className="rounded-md border border-[#e3e3e0] px-3 py-2 dark:border-[#3E3E3A]"
                />
            </label>
            {error && (
                <p id="video-error" role="alert" className="text-sm text-red-600">
                    {error}
                </p>
            )}

            <label className="flex flex-col gap-1 text-sm">
                <span>Légende (facultative)</span>
                <textarea
                    name="caption"
                    value={form.data.caption}
                    onChange={(event) => form.setData('caption', event.target.value)}
                    maxLength={MAX_CAPTION}
                    rows={3}
                    className="rounded-md border border-[#e3e3e0] bg-transparent px-3 py-2 outline-none focus:border-[#1b1b18] dark:border-[#3E3E3A] dark:focus:border-[#EDEDEC]"
                />
                <span className="self-end text-xs text-[#706f6c] dark:text-[#A1A09A]">
                    {form.data.caption.length} / {MAX_CAPTION}
                </span>
            </label>
            {form.errors.caption && <p className="text-sm text-red-600">{form.errors.caption}</p>}

            {form.progress && (
                <div
                    role="progressbar"
                    aria-label="Progression de l’envoi"
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={progress}
                    className="h-2 overflow-hidden rounded-full bg-[#e3e3e0] dark:bg-[#3E3E3A]"
                >
                    <div className="h-full bg-[#1b1b18] dark:bg-[#EDEDEC]" style={{ width: `${progress}%` }} />
                </div>
            )}

            {requestError && (
                <p role="alert" className="text-sm text-red-600">
                    {requestError}
                </p>
            )}

            <button
                type="submit"
                disabled={form.processing || !form.data.video}
                className="rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white disabled:opacity-50 dark:bg-[#EDEDEC] dark:text-[#1b1b18]"
            >
                {form.processing ? 'Envoi en cours…' : 'Publier'}
            </button>
        </form>
    );
}

function describeStatus(status: number): string {
    if (status === 413) {
        return 'Le serveur refuse ce fichier : il est trop volumineux.';
    }
    if (status === 429) {
        return 'Trop d’envois pour le moment (10 par heure). Réessaie un peu plus tard.';
    }
    return `L’envoi a échoué (erreur ${status}). Réessaie dans un instant.`;
}
