# Leçon étape 1 – tâche 4 : l'envoi d'une vidéo

Objectif : un utilisateur connecté ouvre `GET /videos/create`, envoie un fichier avec `POST /videos`, et le serveur : **1.** vérifie le fichier (type réel, taille, légende) ; **2.** applique les **quotas** ; **3.** crée une ligne `Video` en `processing` ; **4.** copie le fichier sur le disque `videos` ; **5.** pousse le job `ProcessVideo` sur la file `media` ; **6.** redirige vers la page de la vidéo.

Rappels de la leçon 1 : **struct**, **`Option<T>`**, **`Result` / `?`**, **async/await**, **ownership / `&`**, **modules**. Nouveautés : un **extracteur** (un argument de handler que le framework remplit pour nous), une **macro** qui sort de la fonction (`invalid!`), et un **middleware** (`Throttle`).

## Pourquoi tant de précautions ? (la sécurité d'abord)
- **Le nom et le type annoncés par le navigateur mentent.** Un pirate envoie `virus.exe` en l'appelant `clip.mp4`, avec `Content-Type: video/mp4`. La règle `mimes(...)` du framework lit donc les **premiers octets du fichier** (sa « signature », ce qu'on appelle *content sniffing*) et ignore le nom. Un fichier texte « renommé en mp4 » est refusé.
- **Jamais de chemin dérivé du nom du client.** Si on stockait `uploads/<nom du client>`, un nom comme `../../autre` ou le nom d'un fichier existant pourrait écraser les fichiers d'un autre. Le fichier est donc écrit sous `{public_id}/upload`, où `public_id` est un UUID que **nous** avons généré.
- **Quotas** : sans eux, un seul compte pourrait remplir le disque (500 Mo max par personne, 20 envois par 24 h).
- **Rate limit** (`Throttle`) : 10 envois par heure et par utilisateur, pour qu'une boucle de requêtes ne monopolise pas le serveur (chaque envoi déclenche un job ffmpeg, coûteux).
- **Rien de lu en entier en mémoire** : le framework écrit l'envoi dans un fichier temporaire, et on le recopie sur le disque par morceaux. On n'appelle jamais `bytes()` (qui chargerait toute la vidéo en RAM).

## `src/lib.rs`
- L10 `pub mod queries;` : nouvelle ligne. Sans elle, Rust ignore le dossier `src/queries/`. `pub` rend le module visible depuis `tests/` et depuis le reste du crate. *(modules)*

## `src/http/mod.rs`
Trois lignes `pub mod handlers; pub mod middleware; pub mod requests;`. La troisième (`requests`) est nouvelle : elle charge `src/http/requests/mod.rs`.

## `src/http/requests/mod.rs`
- L1 `mod store_video;` : charge le fichier `store_video.rs`, **privé** au module `requests` (personne d'autre n'a besoin de connaître son chemin).
- L3 `pub use store_video::StoreVideo;` : **ré-exporte** le type : on écrira `crate::http::requests::StoreVideo` au lieu de `…::store_video::StoreVideo`.

## `src/http/requests/store_video.rs` : le formulaire validé
- L1 `use laravel::http::UploadedFile;` : le type du framework qui représente un fichier reçu (un fichier temporaire + des informations).
- L3-7 `///` : commentaire de documentation. Il rappelle que `mimes` lit le contenu du fichier.
- L8 `#[laravel::input]` : **attribut** (macro) qui transforme la struct en « entrée HTTP » : le framework sait la remplir depuis le formulaire multipart.
- L9 `#[validate(authenticated)]` : cette entrée n'est valide que si quelqu'un est connecté (en plus du middleware `Authenticate` de la route : ceinture et bretelles).
- L10 `pub struct StoreVideo { … }` : une **struct** avec deux champs. `pub` sur la struct *et* sur chaque champ, car le handler vit dans un autre module et doit lire `form.video` / `form.caption`.
- L11 `#[validate(required, mimes("video/mp4", "video/quicktime"), max_kilobytes(15360))]` : trois règles sur le champ suivant. `required` = obligatoire ; `mimes` = type **réel** mp4 ou mov (`quicktime`) ; `max_kilobytes(15360)` = au plus 15 360 Kio (15 Mio). Notre limite est volontairement **sous** celle du serveur (16 Mo par défaut, `LimitUploads`) pour que ce soit notre message de validation qui s'affiche, pas une erreur 413.
- L12 `pub video: UploadedFile` : le fichier. Pas d'`Option` : il est obligatoire.
- L13 `#[validate(max_length(300))]` : la légende fait au plus 300 caractères.
- L14 `pub caption: Option<String>` : la légende est **facultative** : `None` si elle est absente, `Some(texte)` sinon. *(Option)*

## `src/queries/mod.rs`
- L1 `pub mod quota;` : un seul sous-module pour l'instant.

## `src/queries/quota.rs` : les deux questions du quota
- L1 `//!` : documentation du module entier (c'est `//!`, pas `///`, car elle décrit ce qui contient).
- L3 `use laravel::db::{self, col};` : `db` pour écrire `db::table(...)`, `col` pour désigner une colonne (`col("user_id")`).
- L4 `use laravel::time::{Dates, ToSpan};` : `ToSpan` donne `24.hours()` (une durée écrite avec un nombre) ; `Dates` donne `.minus(...)` sur une date.
- L7 `pub const STORAGE_LIMIT_BYTES: u64 = 524_288_000;` : une **constante** (valeur fixe connue à la compilation), un entier positif 64 bits ; les `_` aident à lire. 500 Mo = 500 x 1024 x 1024 = 524 288 000 octets (un total **exactement égal** à la limite est accepté ; un octet de plus est refusé).
- L10 `pub const DAILY_UPLOAD_LIMIT: u64 = 20;` : 20 envois par 24 h.
- L14 `pub async fn bytes_used(user_id: u64) -> laravel::Result<u64>` : fonction **asynchrone** (elle attend la base de données). Elle renvoie un `Result` : `Ok(octets)` ou une erreur de base. *(async, Result)*
- L15-20 : construit la requête SQL avec le *query builder* : table `videos`, **filtre** sur l'utilisateur (L16), sur `status` différent de `failed` (L17 : une vidéo échouée a perdu son fichier, elle libère le quota), sur `purged_at` vide (L18 : une vidéo purgée n'a plus de fichiers non plus), puis `sum("size_bytes")` (L19) additionne les tailles.
- L15 `let total: Option<i64>` : `sum` renvoie `None` quand aucune ligne ne correspond (la somme de rien n'existe pas en SQL). On doit **écrire le type** pour que Rust sache décoder le résultat. *(Option)*
- L16 `user_id as i64` : conversion de `u64` en `i64` (type attendu par PostgreSQL pour une colonne `bigint`).
- L20 `.await?` : attend la base ; le **`?`** renvoie l'erreur à l'appelant si ça échoue.
- L22 `Ok(total.unwrap_or(0).max(0) as u64)` : `None` devient 0 (`unwrap_or(0)`), on empêche un nombre négatif (`.max(0)`), puis on convertit en `u64`. La dernière expression sans `;` est la valeur renvoyée.
- L26-34 `uploads_last_24h` : même principe, mais on **compte** (`count()`) les lignes de l'utilisateur créées depuis `since`.
- L27 `laravel::now().minus(24.hours()).timestamp()` : l'instant présent moins 24 h, converti en `Timestamp` (le type que la base comprend). On passe toujours par `laravel::now()` (jamais l'horloge du système) pour que les tests puissent déplacer le temps.
- L33 `.await` sans `?` : c'est la dernière expression, qui est déjà un `Result<u64>` : on le renvoie tel quel. On compte **toutes** les lignes, même `failed` : un envoi raté a quand même coûté du travail.

## `src/http/handlers/videos.rs` : les trois handlers
- L1-6 `use` : `Authenticated<User>` (l'utilisateur connecté), `inertia`/`props!` (pages React), `create!` (insérer une ligne), le prélude (`Redirect`, `Valid`, `redirect!`) et `invalid!` (erreur de validation faite à la main).
- L7 `use crate::http::handlers::videos;` : le module s'importe lui-même pour écrire `videos::show` dans `redirect!` (le framework retrouve la route **par son handler**, pas par son URL).
- L8-12 : nos propres types : `StoreVideo`, `ProcessVideo`, les chemins du disque, `User`/`Video`, `quota`.
- L14-16 `create()` : renvoie la page Inertia `videos/Create` sans donnée. (La page React sera écrite à la tâche 7.)
- L18 `pub async fn store(user: Authenticated<User>, Valid(form): Valid<StoreVideo>) -> laravel::Result<Redirect>` : **deux extracteurs**. `Authenticated<User>` donne l'utilisateur de la session. `Valid(form): Valid<StoreVideo>` : le framework lit le formulaire, applique **toutes** les règles du L11-13 de `store_video.rs` ; si l'une échoue, **le handler n'est jamais appelé** (redirection avec erreurs, ou 422). Le motif `Valid(form)` **déstructure** l'enveloppe et nous donne directement `form`. *(struct, ownership : `form` nous appartient)*
- L19 `let user_id = user.id as u64;` : l'identifiant, converti en `u64` pour les fonctions de quota.
- L20 `let size = form.video.size();` : la taille réelle du fichier en octets (mesurée par le serveur, pas annoncée par le navigateur).
- L22-24 : si les octets déjà utilisés **plus** ce fichier dépassent 500 Mo, `invalid!(video => "…")` : cette **macro** fait un `return Err(...)` qui devient une erreur sur le champ `video` (redirection en arrière avec le message, ou 422 pour du JSON). Rien n'est créé ni stocké. Le `?` du L22 propage une éventuelle panne de base.
- L25-27 : même chose pour la limite journalière (`>=` : à 20 envois déjà faits, le 21e est refusé).
- L29-35 `create!(Video { … })` : insère la ligne. `public_id` : un UUID version 7 généré par nous (L30). `user: &*user` (L31) : on emprunte (`&`) l'utilisateur à l'intérieur de l'enveloppe `Authenticated` (`*user` l'ouvre, `&` l'emprunte, on ne le déplace pas). `caption: form.caption` (L32) **déplace** la légende hors de `form` (ownership). `size_bytes: size as i64` (L33) : la taille de l'envoi compte dans le quota dès cet instant, avant même le traitement. Le `status` reste `processing` (valeur par défaut du modèle).
- L38 `VideoPaths::for_video(&video.public_id)` : les chemins du disque, **dérivés du seul `public_id`** (tâche 2).
- L39-43 `form.video.store_as(video.public_id.to_string(), "upload").disk(VIDEOS_DISK).await` : copie le fichier temporaire vers le disque `videos`, dans le dossier `public_id`, sous le nom `upload`. Nom 100 % choisi par nous. Le framework copie par morceaux. Le résultat n'est **pas** propagé avec `?` tout de suite : on veut nettoyer d'abord (voir plus bas).
- L45-48 `match stored { Ok(_) => …, Err(error) => Err(error) }` : si le fichier est stocké, on pousse le job `ProcessVideo { video_id }` (L46) ; sinon on transmet l'erreur telle quelle. Le `_` signifie « je n'ai pas besoin de la valeur ». Le job **dérive son choix de file de son attribut** `#[job(queue = "media")]` : pas besoin de `.on_queue("media")` ici, le test (ci-dessous) le prouve.
- L50-55 : si le stockage **ou** la mise en file a échoué, on supprime le fichier (L52, `let _ =` ignore une éventuelle erreur de suppression : le fichier n'existe peut-être pas) et la ligne (L53), puis on renvoie l'erreur (L54). Ainsi aucune ligne `processing` ne reste sans fichier ni job.
- L57 `Ok(redirect!(videos::show, &video))` : redirige vers `/videos/{public_id}` ; le framework fabrique l'URL à partir de la route et de la vidéo (`&video` emprunte la vidéo, la clé de route est `public_id`).
- L60-62 `show(video: Video)` : **liaison de modèle** : l'URL contient le `public_id`, le framework charge la `Video` correspondante, ou répond 404 si elle n'existe pas. Page provisoire : la tâche 5 remplace ce corps. Seul l'identifiant public est envoyé à la page.

## `src/http/handlers/mod.rs`
- L4 `pub mod videos;` : ajoute le module `videos` à la liste (ordre alphabétique).

## `src/routes/web.rs`
- L2 `use laravel::http::middleware::Throttle;` : importe le limiteur de débit.
- L5 : ajoute `videos` à la liste des handlers importés.
- L17 `route.middleware(Authenticate).group(|route| { … })` : tout ce qui est dans ce groupe exige d'être connecté (sinon redirection vers `/login`). Ce groupe existait déjà.
- L21 `route.get("/videos/create", videos::create);` : le formulaire. Déclarée **avant** L25 : sinon `/videos/create` pourrait être pris pour un `public_id` « create » par la route à paramètre.
- L22-24 `route.post("/videos", videos::store).middleware(Throttle::per_hour(10).bucket("video-uploads"))` : l'envoi, limité à **10 par heure et par utilisateur** (le compteur est par utilisateur connecté) ; au-delà, réponse 429. `bucket("video-uploads")` donne son **propre compteur** à cette route : d'autres routes limitées à 10/h ne le partagent pas.
- L25 `route.get("/videos/{video:public_id}", videos::show);` : `{video:public_id}` signifie « le segment s'appelle `video` et on cherche la vidéo par sa colonne `public_id` » (et non par l'`id` numérique, qui permettrait de deviner les URL).

## `tests/video_upload.rs`
Les tests s'écrivent **avant** le code : on les a vus échouer (handler provisoire) puis passer.
- L1-8 `use` : le job, les chemins, les modèles, `Attachment` (un fichier à joindre à une requête de test), `queue` et `storage` (les faux), `TryStreamExt` (pour collecter un flux), le prélude de test.
- L10-13 : les deux messages d'erreur attendus et la limite de stockage (`STORAGE_LIMIT`), en constantes.
- L15-22 `stored_files` : compte les fichiers présents sur le **faux disque** (`all_files("")` liste tout, y compris les sous-dossiers ; `try_collect` rassemble le flux dans un `Vec`). `&FakeDisk` : on **emprunte** le disque, on ne le consomme pas. `.expect("…")` : plante le test avec ce message si la lecture échoue.
- L24-32 `seed_videos` : crée une vidéo d'un utilisateur avec une taille donnée. Le paramètre `factory: fn() -> VideoFactory` est un **pointeur de fonction** : on lui passe `|| Video::factory().ready()` ou `.failed()` pour choisir l'état. `.for_(Video::user, user)` rattache la vidéo à l'utilisateur ; `.state(move |video, _| …)` modifie la taille ; `move` copie `total_bytes` dans la fonction anonyme.
- L34-37 `guests_cannot_see_the_upload_form` : sans connexion, `GET /videos/create` redirige vers `/login`.
- L39-46 : connecté (`acting_as`), la page s'affiche (200).
- L48-59 `guests_cannot_upload` : un invité qui poste est redirigé vers `/login`, sans ligne en base ni fichier.
- L61-95 `a_user_can_upload_a_video` : **le chemin heureux**. `storage::fake` (L61) remplace le disque `videos` par un dossier temporaire ; `queue::fake()` (L62) intercepte les jobs. `.from("/videos/create")` (L68) dit d'où vient la requête (nécessaire au framework pour les redirections « retour »). `.form(...)` envoie la légende, `.attach("video", Attachment::from_path(...))` joint la vraie petite vidéo `tests/fixtures/tiny.mp4` (H.264 + AAC, 11 347 octets). Les assertions : redirection vers la page de la vidéo (L74), propriétaire, statut `Processing`, légende, taille égale à celle du fichier (L78-81) ; le fichier existe sous `{public_id}/upload` et c'est le **seul** (L84-86) ; le job est poussé **une fois** (L87) et sur la file `media` (L90-92, `job.queue() == "media"`).
- L97-115 `a_text_file_renamed_mp4_is_rejected` : `b"hello"` nommé `clip.mp4` est refusé (`assert_invalid(&["video"])`) : le contenu ne ressemble pas à une vidéo. Aucune ligne, aucun fichier, aucun job (`assert_nothing_pushed`).
- L117-149 `a_file_over_15_mb_is_rejected` : on prend le vrai début de `tiny.mp4` et on le **complète de zéros** (`resize`) jusqu'à 15 361 Kio : le type est reconnu, seule la taille pose problème. Selon la couche qui réagit en premier, la réponse est 413, 422, ou (ce qu'on observe) une redirection en arrière avec erreur sur `video` (302). Dans tous les cas : aucune ligne, aucun fichier, aucun job.
- L151-168 : une légende de 301 caractères (`"a".repeat(301)`) est refusée sur le champ `caption`.
- `STORAGE_LIMIT` (en haut du fichier) : 524 288 000, la même limite que le code. Les tests de quota partent de cette valeur plutôt que d'un nombre « à peu près ».
- `the_storage_quota_is_enforced` : limite moins 1 000 octets déjà en base (vidéo prête) ; avec les 11 347 octets du fichier on dépasse, l'envoi est refusé avec le message de stockage ; une seule ligne reste, rien n'est stocké.
- `a_total_exactly_at_the_storage_limit_is_accepted` : on prépare limite moins la taille du fichier : le total est **exactement** la limite, l'envoi est accepté (le code refuse seulement avec `>`).
- `one_byte_over_the_storage_limit_is_refused` : un octet de plus que ce cas, donc refusé. Les deux tests encadrent la frontière.
- `the_storage_quota_is_per_user` : le quota est **par utilisateur** : un autre utilisateur dépasse la limite, cela ne compte pas pour nous.
- `failed_videos_do_not_count_toward_storage` : une vidéo `failed` au-dessus de la limite ne compte pas : l'envoi passe (2 lignes ensuite).
- `the_daily_limit_is_enforced` : 20 vidéos créées maintenant ; la 21e est refusée avec le message journalier.

## À retenir
- On **valide par le contenu**, on **nomme les fichiers nous-mêmes**, on **limite** (taille, quota, débit) et on **nettoie** si une étape échoue.
- Un handler Rust déclare ce dont il a besoin dans sa **signature** (utilisateur, formulaire validé, modèle) : si c'est invalide, il n'est jamais appelé.
- `?` propage les pannes ; `invalid!` signale une faute de l'utilisateur.
