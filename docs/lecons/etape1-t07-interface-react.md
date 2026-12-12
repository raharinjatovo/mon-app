# Leçon étape 1 – tâche 7 : l'interface React (fil vertical, lecteur, envoi, page vidéo)

Objectif : le visiteur ouvre `/`, voit **une vidéo par écran**, fait défiler vers le haut ou le bas, et la vidéo visible se lance toute seule (sans son). Un utilisateur connecté publie une vidéo sur `/videos/create` et arrive sur la page de la vidéo, qui se met à jour toute seule pendant la préparation. Le serveur Rust ne change presque pas : il pose les balises d'aperçu de lien (OpenGraph) dans le HTML.

Rappels côté React : **composant** (une fonction qui renvoie du JSX), **props**, **`useState`** (une valeur qui fait redessiner l'écran quand elle change), **`useEffect`** (du code à lancer *après* l'affichage, avec une fonction de **nettoyage**). Nouveautés : **`useRef`** (une boîte qui garde une valeur *sans* redessiner), **`useCallback`**, **IntersectionObserver**, **`fetch` + `AbortController`**, **promesse** (`Promise`), **hook personnalisé** (une fonction qui commence par `use` et range de la logique réutilisable).

## Les grandes idées
1. **Un hook = une responsabilité.** `useInView` répond à « cet élément est-il à l'écran ? », `useCursorFeed` à « donne-moi la suite du fil ». Les composants n'ont plus qu'à les brancher.
2. **Seules 3 vidéos ont un `<video>`** : l'active et ses deux voisines. Une page de 200 vidéos ne télécharge donc pas 200 fichiers. Les autres écrans affichent juste l'image d'aperçu (le « poster »).
3. **Le son est un choix commun.** L'état « muet / son » vit dans `VideoFeed` et descend à tous les lecteurs : si tu actives le son, la vidéo suivante a le son aussi. Les navigateurs interdisent le son sans geste de l'utilisateur, donc on démarre **muet**.
4. **Le navigateur peut refuser `play()`.** La promesse est donc toujours « rattrapée » (`catch`) ; sinon : erreur « unhandled rejection » dans la console.
5. **Un échec réseau ne casse rien** : les vidéos déjà affichées restent, un message court apparaît avec un bouton « Réessayer », et on ne réessaie **jamais** tout seul en boucle.
6. **Les balises OpenGraph sont posées par le serveur.** Les robots d'aperçu (messageries, réseaux) ne lancent pas JavaScript : une balise ajoutée par React serait invisible pour eux.

## `resources/js/hooks/useInView.ts` (38 lignes)
- L1 `import { useEffect, useState } from 'react';` : les deux outils de React dont on a besoin.
- L2 `import type { RefObject } from 'react';` : `import type` = on n'importe qu'un **type** (il disparaît à la compilation). `RefObject` : le type d'une « référence » vers un élément de la page.
- L4-6 `interface Options { threshold?: number; }` : la forme du 2ᵉ paramètre. `?` : facultatif. `threshold` (seuil) : la part de l'élément qui doit être visible, de 0 à 1.
- L8-9 `const EPSILON = 1e-6;` : `1e-6` s'écrit 0,000001. C'est seulement un **garde-fou contre les erreurs d'arrondi** des nombres décimaux (un « 0,6 » peut être calculé « 0,5999999 »). Elle doit rester **très petite** : le navigateur ne signale le passage sous le seuil qu'**une seule fois**, au premier échantillon sous 0,6. Avec une marge plus grande (0,001 par exemple), un échantillon à 0,5995 serait encore compté « visible », et aucun autre rappel n'arriverait : la carte resterait « visible » à tort. Un pixel d'une carte de 2160 px vaut déjà environ 0,0005, donc une marge de 0,001 dépasse un pixel ; 1e-6 est bien en dessous.
- L11 : commentaire de documentation (`/** … */`).
- L12 `export default function useInView(ref, { threshold = 0.6 }: Options = {}): boolean {` : le nom commence par `use` (règle de React pour les hooks). Le paramètre `{ threshold = 0.6 }` **déstructure** l'objet et met **0.6** (60 %) par défaut ; `= {}` à la fin permet d'appeler `useInView(ref)` sans 2ᵉ argument. Renvoie un `boolean`.
- L13 `const [inView, setInView] = useState(false);` : l'état « visible ? », faux au départ. `setInView` le change et redessine.
- L15 `useEffect(() => {` : code lancé après l'affichage (et à chaque fois que les valeurs de L35 changent).
- L16 `const element = ref.current;` : l'élément réel de la page (`null` tant qu'il n'est pas affiché).
- L17-19 `if (!element) { return; }` : rien à observer, on sort.
- L21 `new IntersectionObserver(` : un **observateur** fourni par le navigateur. Il prévient quand un élément entre ou sort de l'écran, sans qu'on écoute le défilement à la main (beaucoup plus léger). Avec un seuil de 0,6, il rappelle notre fonction **à chaque fois que la part visible traverse 60 %**, dans les deux sens (en montant et en descendant), et une fois au tout début.
- L22-28 : la fonction appelée à chaque changement. `entries` : la liste des changements.
- L23 `const latest = entries[entries.length - 1];` : on prend le **dernier** (le plus récent).
- L24-27 `if (latest) { … }` : le `if` protège le cas d'une liste vide (TypeScript l'exige).
- L25-26 `setInView(latest.isIntersecting && latest.intersectionRatio >= threshold - EPSILON);` : **piège** : `isIntersecting` est vrai dès le **premier pixel** visible, pas à 60 %. Le seuil ne sert qu'à *déclencher* l'appel. Il faut donc aussi comparer la part réellement visible, `intersectionRatio` (de 0 à 1), au seuil. `- EPSILON` absorbe l'arrondi. Sans cette comparaison, une carte serait « visible » à 1 % et la vidéo précédente serait mise en pause alors qu'elle occupe encore presque tout l'écran.
- L29 `{ threshold },` : le seuil donné à l'observateur.
- L32 `observer.observe(element);` : on commence à surveiller.
- L34 `return () => observer.disconnect();` : la **fonction de nettoyage**. React l'appelle quand le composant disparaît ou quand les valeurs de L35 changent : on arrête de surveiller, pas de fuite mémoire.
- L35 `}, [ref, threshold]);` : la liste de **dépendances** : l'effet se relance seulement si l'une change.
- L37 `return inView;` : la valeur que le composant utilise.

**Cas « je défile un peu, puis je reviens »** (la vidéo 0 est active) : à 40 % de visibilité, la carte 0 traverse 60 % vers le bas : `inView` passe à faux. La carte 1 est à 40 % aussi : jamais 60 %, donc aucun appel, et `activeIndex` reste 0 : la vidéo 0 continue de jouer, elle est encore en grande partie à l'écran. On revient : la carte 0 retraverse 60 % vers le haut, `inView` repasse à vrai, `onActivate(0)` ne change rien. Au repos, il n'y a qu'une carte à plus de 60 % (l'aimant place une carte pile à l'écran), et c'est la seule active.

## `resources/js/hooks/useCursorFeed.ts` (80 lignes)
- L1 : `useCallback` (garde la **même** fonction d'un affichage à l'autre), `useEffect`, `useRef`, `useState`.
- L3 `import type { FeedPage, Video } from '../types/video';` : les types de `resources/js/types/video.ts` (la forme du JSON du serveur).
- L5-12 `interface CursorFeed` : ce que renvoie le hook : `videos` (la liste), `loadMore` (charger la suite), `retry` (réessayer après un échec), `hasMore` (reste-t-il une suite ?), `loading` (un chargement est en cours), `failed` (le dernier a échoué).
- L14 : commentaire qui résume les 3 garanties : un appel à la fois, pas de doublon, pas de boucle après un échec.
- L15 `export default function useCursorFeed(initial, initialCursor, endpoint): CursorFeed {` : `initial` = les 10 premières vidéos déjà envoyées par la page ; `initialCursor` = le curseur de la suite (`null` s'il n'y en a pas) ; `endpoint` = `'/feed'`.
- L16 `useState(initial)` : la liste affichée, qui commence par les vidéos initiales.
- L17 `useState(initialCursor !== null)` : `hasMore` est vrai si un curseur existe.
- L18-19 : `loading` et `failed`, faux au départ. Ce sont des états : les changer redessine (message « Chargement… », bouton « Réessayer »).
- L21 `const cursor = useRef(initialCursor);` : le curseur courant. C'est une **ref** : le modifier ne redessine pas, et sa valeur est toujours la plus récente (pas figée dans une closure).
- L22 `busy` : « un appel est en cours ». Une ref, pour que deux appels très rapprochés voient la **même** valeur (un état ne serait pas encore à jour).
- L23 `broken` : « le dernier appel a échoué, ne pas relancer tout seul ».
- L24 `controller` : l'`AbortController` de l'appel en cours (de quoi l'annuler).
- L26 `useEffect(() => () => controller.current?.abort(), []);` : la fonction de nettoyage annule l'appel en cours quand on quitte la page. `?.` : « s'il y en a un ». `[]` : l'effet ne s'installe qu'une fois.
- L28 `const fetchNext = useCallback(async () => {` : la fonction qui charge la page suivante. `async` : elle contient des `await`.
- L29-31 `if (busy.current || broken.current || cursor.current === null) { return; }` : **les trois garde-fous** : déjà en cours, ou en échec, ou plus de suite : on ne fait rien. C'est ce qui évite les appels en double et les boucles.
- L33 `busy.current = true;` : on prend le « verrou ».
- L34 `setLoading(true);` : on affiche « Chargement… ».
- L35 `controller.current = new AbortController();` : un nouveau contrôleur pour cet appel.
- L37 `try {` : tout ce qui suit peut échouer.
- L38-42 `await fetch(url, { headers, credentials, signal })` : l'appel réseau. `encodeURIComponent` protège le curseur dans l'URL (il contient des caractères spéciaux). `Accept: 'application/json'` : on veut du JSON. `credentials: 'same-origin'` : on envoie les cookies de **notre** site. `signal` : permet d'annuler. `await` : on attend la réponse sans bloquer la page.
- L43-45 `if (!response.ok) { throw new Error(…) }` : `fetch` ne plante **pas** sur une erreur 500 ou 429 ; il faut le tester. `throw` saute directement au `catch` (L58).
- L47 `const page = (await response.json()) as FeedPage;` : lit le corps JSON. `as FeedPage` : « fais confiance, c'est cette forme » (TypeScript ne peut pas le vérifier).
- L48-50 : on vérifie quand même que `videos` est bien une liste ; sinon c'est un échec (par exemple une page HTML d'erreur).
- L52 `cursor.current = page.next_cursor;` : on retient la nouvelle suite (`null` = fin).
- L53 `setHasMore(page.next_cursor !== null);` : met à jour l'état.
- L54-57 `setVideos((current) => { … })` : version **fonctionnelle** de `setState` : on reçoit la liste *actuelle*. L55 `new Set(current.map(v => v.public_id))` : l'ensemble des identifiants déjà affichés. L56 `[...current, ...page.videos.filter(v => !known.has(v.public_id))]` : l'ancienne liste puis **seulement** les vidéos pas encore vues (**pas de doublon**).
- L58 `} catch (error) {` : on arrive ici sur toute erreur (réseau coupé, 500, JSON cassé).
- L59 `if (!(error instanceof DOMException && error.name === 'AbortError'))` : une annulation volontaire (L26) n'est **pas** un échec. Tout le reste en est un.
- L60 `broken.current = true;` : plus aucun appel automatique (L29).
- L61 `setFailed(true);` : affiche le message et le bouton.
- L63 `} finally {` : s'exécute **dans tous les cas**.
- L64-65 : on rend le verrou et on masque « Chargement… ». Donc jamais « bloqué en chargement ».
- L67 `}, [endpoint]);` : dépendance : la fonction ne change que si l'adresse change.
- L69-73 `retry` : L70 `broken.current = false;` lève l'interdit ; L71 `setFailed(false);` cache le message ; L72 `void fetchNext();` relance (`void` : on ne s'occupe pas de la promesse renvoyée). C'est le **seul** chemin pour réessayer : l'utilisateur doit cliquer.
- L75-77 `loadMore` : appelle `fetchNext` ; enveloppée dans `useCallback` pour garder la **même** identité (sinon l'effet de `VideoFeed` se relancerait à chaque affichage).
- L79 `return { videos, loadMore, retry, hasMore, loading, failed };` : tout ce que le composant peut lire.

## `resources/js/components/VideoPlayer.tsx` (108 lignes)
- L1 `useEffect, useRef, useState` : les trois hooks utilisés.
- L3 `import type { Video }` : le type d'une vidéo.
- L5-12 `interface Props` : `video` ; `autoPlay` (vrai = « doit jouer maintenant », donc visible ; faux = pause) ; `muted` (muet ?) ; `onToggleMute` (la fonction à appeler au clic sur le bouton son : **le parent décide**, le son est partagé) ; `preload?` (`'auto'` : le navigateur télécharge tout de suite ; `'metadata'` : seulement la durée et la taille).
- L14-19 `function play(element)` : une fonction utilitaire en dehors du composant. L16 `element.play()` renvoie une **promesse** ; le navigateur la **rejette** s'il refuse la lecture automatique (ou si un `pause()` arrive entre-temps). L16 `.catch(() => { … })` la rattrape ; le commentaire L17 explique pourquoi le corps est vide : la vidéo reste en pause, et le bouton « Lire » permet de réessayer d'un clic (un geste de l'utilisateur est toujours accepté).
- L21 `export default function VideoPlayer({ video, autoPlay, muted, onToggleMute, preload = 'metadata' }: Props) {` : déstructure les props. `preload` vaut `'metadata'` par défaut.
- L22 `const element = useRef<HTMLVideoElement>(null);` : une ref vers la balise `<video>` réelle (pour appeler `play()` et `pause()`, qui n'existent pas en JSX).
- L23 `playing` : l'état « en lecture » (sert à l'étiquette du bouton et au bouton « Lire »).
- L24 `broken` : l'état « le fichier ne se lit pas ».
- L26-30 : un effet qui recopie `muted` sur l'élément réel. Pourquoi ? L'attribut `muted` de React n'est lu qu'à la création de la balise ; pour changer le son d'une vidéo **déjà affichée**, il faut écrire la **propriété** `element.current.muted`. L30 `[muted]` : relancé à chaque changement.
- L32-43 : l'effet « lecture / pause » : L33 récupère l'élément ; L34-36 sort s'il n'existe pas ; L38-39 si `autoPlay` : `play(current)` ; L40-41 sinon `current.pause()`. L43 `[autoPlay]` : relancé quand la vidéo devient visible ou cesse de l'être. Il est déclaré **après** l'effet du son : au moment de jouer, le muet est déjà posé (condition pour que le navigateur accepte).
- L45-56 `function togglePlay()` : clic sur l'écran. L46-49 : même garde ; L51 `if (current.paused)` : en pause → `play`, sinon `pause`.
- L58-59 `return ( <div className="relative h-full w-full bg-black">` : le conteneur remplit le parent ; `relative` sert d'ancre aux boutons `absolute`.
- L60-72 `<video …/>` : L61 `ref={element}` relie la ref ; L62 `src` : l'adresse du fichier ; L63 `poster` : l'image avant la lecture ; L64 `preload` ; L65 `muted` ; L66 `loop` : repart au début à la fin ; L67 `playsInline` : sur iPhone, lit **dans la page** au lieu de passer en plein écran ; L68-69 `onPlay` / `onPause` : le navigateur nous prévient, on met `playing` à jour (la **source de vérité** est la balise, pas notre bouton) ; L70 `onError` : le fichier est introuvable ou illisible ; L71 les classes (voir plus bas).
- L74-80 : si `broken`, un paragraphe `role="alert"` (annoncé par les lecteurs d'écran) « Impossible de lire cette vidéo. » remplace les boutons.
- L82-105 : sinon deux boutons.
- L83-94 : le grand bouton **qui couvre toute la vidéo** (`absolute inset-0`) : cliquer sur l'image lit ou met en pause. L84 `type="button"` ; L85 `onClick={togglePlay}` ; L86 `aria-label` : le **nom accessible**, il change avec l'état (« Mettre la vidéo en pause » / « Lire la vidéo »), car ce bouton n'a pas de texte visible quand la vidéo joue ; L89-93 : quand elle ne joue pas, une pastille « Lire » apparaît au centre.
- L96-103 : le bouton son : `onClick={onToggleMute}` (L98) ; L99 son nom accessible dit **l'action** (« Activer le son » quand c'est muet) ; L102 le texte visible dit **l'état** (« Son coupé » / « Son activé »).

### Classes Tailwind du lecteur, par groupe
- **Taille et position** : `relative` (ancre), `h-full w-full` (100 % du parent), `absolute inset-0` (colle aux 4 bords du parent), `right-3 bottom-4` (marges depuis la droite et le bas), `flex items-center justify-center` (centre le contenu).
- **Couleurs** : `bg-black` (fond noir), `bg-black/60` (noir à 60 % d'opacité, la pastille reste lisible sur n'importe quelle image), `hover:bg-black/80` (plus sombre au survol), `text-white`.
- **Forme et texte** : `object-contain` (la vidéo est entière, sans être rognée), `rounded-full` (pilule), `px-5 py-2` / `px-4 py-2` (marges intérieures), `text-sm font-medium`, `p-6 text-center` (message d'erreur).
- **Clavier** : `focus-visible:outline-2 focus-visible:outline-white` (un contour **seulement quand on navigue au clavier**, pas au clic) ; `focus-visible:-outline-offset-4` rentre le contour dans le grand bouton pour qu'il ne soit pas coupé.

## Les autres fichiers (vue d'ensemble)
- `types/video.ts` : les types `Video`, `FeedPage`, `SharedProps`. Ils **copient** la forme de `VideoResource` côté Rust : `failure_reason?` est facultatif car le serveur ne l'envoie qu'à l'auteur.
- `VideoCard.tsx` : un écran. `useInView(card)` (seuil 60 %) dit si la carte est visible ; un effet appelle `onActivate(index)`. `mounted = Math.abs(index - activeIndex) <= 1` : `<video>` seulement pour l'active et ses voisines. `preload` vaut `'auto'` pour l'active et la **suivante**, `'metadata'` pour la précédente. Le nom de l'auteur et la légende sont affichés comme **texte** (React échappe tout, jamais de `dangerouslySetInnerHTML`).
- `VideoFeed.tsx` : le conteneur. Classes : `h-dvh` (toute la hauteur de l'écran, y compris sur mobile avec sa barre d'adresse), `snap-y snap-mandatory` (le défilement **s'aimante** : on s'arrête toujours pile sur une vidéo), `overflow-y-scroll` (défile), `overscroll-y-contain` (ne fait pas défiler la page derrière). Sur chaque carte : `snap-start snap-always` (l'aimant est en haut de la carte et on ne peut pas sauter par-dessus). `tabIndex={0}` rend le fil **atteignable au clavier** : les flèches et Page suivante / précédente défilent d'une vidéo. L'effet appelle `loadMore()` quand l'index actif est à **3** vidéos de la fin. Un dernier écran affiche « Chargement… », « Tu as tout vu » ou le message d'échec avec « Réessayer ».
- `AppHeader.tsx` : le nom de l'application vient des props partagées (`usePage().props.name`), jamais écrit en dur (le nom est provisoire). Connecté : « Publier une vidéo » et « Se déconnecter » ; invité : « Se connecter » et « Créer un compte ».
- `UploadForm.tsx` : `useForm` d'Inertia gère les données, les erreurs, la progression. À la sélection du fichier, **refus tout de suite** s'il dépasse `15360 * 1024` octets (la même limite que le serveur) ; le serveur reste l'autorité et ses erreurs de validation s'affichent. Pour les erreurs qui ne sont pas des validations (413, 429, réseau coupé), `onHttpException` et `onNetworkError` affichent un message français et `return false` empêche Inertia d'ouvrir sa fenêtre d'erreur brute. La barre est un `div role="progressbar"` avec `aria-valuenow`.
- `pages/videos/Show.tsx` : tant que le statut est `processing`, un `setInterval` toutes les 3 s appelle `router.reload({ only: ['video'] })` (on ne recharge **que** la prop `video`). Le **nettoyage** de l'effet arrête le minuteur quand on quitte la page, ou quand le statut change. Un drapeau `inFlight` évite d'empiler les requêtes si le réseau est lent. Une erreur pendant l'attente (404, 5xx, réseau coupé) est **ignorée** : `onHttpException` et `onNetworkError` renvoient `false` (Inertia n'ouvre pas sa fenêtre d'erreur) et on réessaie au tick suivant. Le drapeau est relâché dans **chaque** issue possible (erreur HTTP, réseau, validation, annulation, fin) : sinon le sondage s'arrêterait pour de bon. **Limite de 5 minutes** (`Show.tsx` L13-14 : `POLL_LIMIT_MS = 5 * 60 * 1000`) : l'effet note l'heure de départ (L27) ; à chaque tick (L30-34), si 5 minutes sont passées, il arrête le minuteur (`clearInterval`) et passe l'état `gaveUp` à `true` (L18). La page affiche alors (L84-95) un message en français et un bouton « Recharger la page » (`window.location.reload()`) : c'est **la personne** qui relance l'attente, jamais une boucle infinie automatique. Sans cette limite, un onglet oublié ouvert sur une vidéo bloquée interrogerait le serveur toutes les 3 s indéfiniment.
- `pages/Feed.tsx` : branche `useCursorFeed(videos, next_cursor, '/feed')` sur `VideoFeed` ; s'il n'y a aucune vidéo, un écran « Aucune vidéo pour le moment ».

## Côté Rust : les balises OpenGraph (`src/http/handlers/videos.rs`)
- `use laravel::head::{self, Head, OgImage, OgType};` : le « head » du framework fabrique les balises `<title>` et `<meta>` **dans le HTML envoyé**.
- Dans `show`, **seulement si** `video.is_publicly_visible()` : `head::merge(Head::new().exact_title(&title).og_title(&title).og_type(OgType::Other("video.other".to_string())).og_image(OgImage::new(&resource.poster_url)))`. Le titre est la légende, ou « Vidéo de {nom} » s'il n'y en a pas. Une adresse d'image relative devient **absolue** automatiquement (les robots l'exigent).
- Une vidéo masquée ou en préparation (vue par son auteur) n'a **aucune** balise : on ne fabrique pas d'aperçu pour un contenu que le public ne peut pas voir.
- Le framework **échappe** le contenu des attributs : une légende `"><script>` sort en `&quot;&gt;&lt;script&gt;`, elle ne peut pas fermer la balise.
- Tests (`tests/video_show.rs`) : balises présentes pour une vidéo prête, titre de repli, absentes pour processing / masquée / échouée, légende hostile échappée, et `component("videos/Show")` / `component("videos/Create")` / `component("Feed")` vérifient que la page React **existe** (le test échoue si le fichier `.tsx` manque).

## Ce qu'on a aussi nettoyé
- `resources/js/welcome/` (l'ancienne page d'accueil) est supprimé : plus personne ne l'utilisait.
- `resources/views/app.html` : `<html lang="fr">`, pour les lecteurs d'écran et les moteurs de recherche.

## À retenir
- Un **hook** isole une logique (visibilité, pagination) ; le **composant** ne s'occupe que de l'affichage.
- Tout ce qui se **branche sur le navigateur** (observateur, minuteur, requête) vient avec son **nettoyage** dans l'effet.
- Une **promesse** peut échouer : toujours un `catch` (ou un `try/catch`).
- Ce que les robots doivent voir se fait **côté serveur**.
