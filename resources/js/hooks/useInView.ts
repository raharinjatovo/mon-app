import { useEffect, useState } from 'react';
import type { RefObject } from 'react';

interface Options {
    threshold?: number;
}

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
                    setInView(latest.isIntersecting);
                }
            },
            { threshold },
        );

        observer.observe(element);

        return () => observer.disconnect();
    }, [ref, threshold]);

    return inView;
}
