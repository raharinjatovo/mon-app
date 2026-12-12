import { useEffect, useState } from 'react';
import type { RefObject } from 'react';

interface Options {
    threshold?: number;
}

/** Garde-fou pour les erreurs d'arrondi des nombres décimaux seulement (très inférieur à un pixel). */
const EPSILON = 1e-6;

/** Vrai tant qu'au moins `threshold` (0 à 1) de l'élément est visible à l'écran. */
export default function useInView(ref: RefObject<Element | null>, { threshold = 0.6 }: Options = {}): boolean {
    const [inView, setInView] = useState(false);

    useEffect(() => {
        const element = ref.current;
        if (!element) {
            return;
        }

        const observer = new IntersectionObserver(
            (entries) => {
                const latest = entries[entries.length - 1];
                if (latest) {
                    // `isIntersecting` est vrai dès le premier pixel : c'est la part visible qu'il faut comparer.
                    setInView(latest.isIntersecting && latest.intersectionRatio >= threshold - EPSILON);
                }
            },
            { threshold },
        );

        observer.observe(element);

        return () => observer.disconnect();
    }, [ref, threshold]);

    return inView;
}
