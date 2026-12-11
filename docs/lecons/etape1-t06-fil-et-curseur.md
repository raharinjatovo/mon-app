# Leçon étape 1 – tâche 6 : le fil « Récents » et la pagination par curseur

Objectif : la page d'accueil `/` affiche les vidéos publiques, les plus récentes d'abord, **10 par 10**. La même liste existe en JSON sur `GET /feed?cursor=…` pour charger la suite quand on fait défiler. L'ancienne page d'accueil « Welcome » disparaît.

Rappels : **struct**, **`Option<T>`**, **`Result` / `?`**, **async/await**, **closure**, **emprunt `&`**, **modules**. Nouveautés : une **constante** (`const`), une fonction qui **renvoie une condition**, le chaînage d'une **requête** (« builder »), un **itérateur** (`iter` / `map` / `collect`).

## Pourquoi un curseur plutôt que des numéros de page ?
Avec des pages numérotées, « page 2 » veut dire « saute les 10 premières lignes » (`OFFSET 10`). Deux défauts :
1. **Doublons et trous.** Tu lis la page 1. Pendant ce temps, 3 vidéos neuves arrivent en haut. Tout glisse de 3 rangs : la page 2 recommence par 3 vidéos que tu as **déjà vues**. Dans l'autre sens (une vidéo supprimée), on **saute** une ligne.
2. **Lenteur.** Pour la page 500, la base lit puis jette 5 000 lignes avant de répondre.

Un **curseur** retient *la dernière ligne vue* (sa date de création et son `id`) et dit : « donne-moi ce qui vient **après celle-là** » (`WHERE created_at < … OR (created_at = … AND id < …)`). Les vidéos neuves n'y changent rien, et la base saute directement au bon endroit grâce à l'index. C'est ce qu'il faut pour un fil infini. En contrepartie, on ne peut pas aller à « la page 7 » : seulement « la suite ».

Pourquoi **deux** colonnes (`created_at` puis `id`) ? Deux vidéos peuvent avoir la **même** date à la seconde près. Sans l'`id` pour les départager, la frontière d'une page pourrait tomber entre elles et l'une disparaîtrait. `(created_at, id)` identifie chaque ligne de façon unique.

Le curseur est un texte opaque (du JSON encodé en base64) : le navigateur le **renvoie tel quel**, il ne le fabrique pas. S'il est faux ou trafiqué, le framework le traite comme **absent** : on obtient la première page, jamais une erreur 500.

## `src/queries/mod.rs`
- L1 `pub mod feed;` : déclare le nouveau fichier `src/queries/feed.rs` (sans cette ligne Rust l'ignore). `pub` : visible depuis `tests/` et les handlers.

## `src/queries/feed.rs`
- L1 `//!` : commentaire de documentation **du module** entier.
- L3 `use laravel::db::Condition;` : le type d'une condition SQL réutilisable (« status = ready »).
- L4 `use laravel::pagination::CursorPaginator;` : le type de la page renvoyée (les éléments + le curseur de la suite).
- L6 `use crate::models::{Video, VideoStatus};` : le modèle et l'enum du statut. `crate::` = « depuis la racine de ce projet ».
- L9 `pub const FEED_PAGE_SIZE: usize = 10;` : une **constante** : valeur fixée à la compilation, nom en MAJUSCULES, type obligatoire. `usize` : entier de la taille d'une adresse mémoire, le type habituel pour des tailles.
- L13 `pub fn visible() -> Condition {` : une fonction **sans paramètre** qui **renvoie une condition**. On ne l'exécute pas : on obtient la description « status = ready AND hidden_at IS NULL AND deleted_at IS NULL », à coller dans n'importe quelle requête.
- L14 : pas de `;` à la fin : c'est la **valeur renvoyée**. `Video::status.eq(VideoStatus::Ready)` : le framework génère une « colonne typée » `Video::status` ; `eq` compare avec une valeur du bon type (comparer avec un texte ne compilerait pas). `&` **combine** deux conditions par « ET » SQL. `is_null()` : `IS NULL`, vrai si la colonne est vide (ni masquée, ni supprimée). Cette règle n'existe qu'ici : le futur fil « abonnements » et les profils appelleront `visible()`, donc une règle de visibilité ne peut pas diverger d'un fil à l'autre. (Elle duplique `Video::is_publicly_visible`, la version « en Rust » pour une vidéo déjà chargée ; les deux sont à garder d'accord.)
- L19 `pub async fn recent(cursor: Option<String>) -> laravel::Result<CursorPaginator<Video>>` : `cursor` : `None` pour la première page, `Some(texte)` pour la suite. `async` car on interroge la base. Renvoie un `Result` : la base peut échouer. `CursorPaginator<Video>` : une page de `Video`.
- L20 `Video::query()` : commence une requête sur la table `videos`.
- L21 `.filter(visible())` : ajoute la condition (L14).
- L22 `.with(Video::user)` : **chargement anticipé** (« eager loading ») de l'auteur : après avoir lu les 10 vidéos, le framework fait **une seule** requête `SELECT … FROM users WHERE id IN (…)` pour tous les auteurs. Sans cette ligne, lire `video.user` **paniquerait** (le framework ne charge jamais une relation en cachette, donc pas de « N+1 » : une requête par vidéo).
- L23-24 `.order_by(Video::created_at.desc()).order_by(Video::id.desc())` : tri **décroissant** : la plus récente d'abord, et à égalité l'`id` le plus grand. C'est ce tri que le curseur retient.
- L25 `.cursor_paginate(FEED_PAGE_SIZE as u64)` : au lieu de tout lire, ne lit que 10 lignes **plus une** (pour savoir s'il y a une suite). `as u64` **convertit** `usize` en `u64`, le type attendu.
- L26 `.cursor(cursor)` : donne le curseur reçu en paramètre. Avec `None`, le framework lit lui-même `?cursor=` dans l'URL ; avec un texte illisible, il prend la première page.
- L27 `.await` : lance vraiment la requête. Pas de `;` : le résultat est renvoyé tel quel (un `Result`).

## `src/http/handlers/mod.rs`
- Ajout de `pub mod feed;` (le handler) ; retrait de `pub mod welcome;`. Le fichier `welcome.rs` et la page `Welcome.tsx` sont supprimés.

## `src/routes/web.rs`
- L5 : on importe `feed` à la place de `welcome`.
- L8 `route.get("/", feed::index);` : `/` affiche maintenant le fil (page Inertia).
- L9 `route.get("/feed", feed::json);` : la même liste en JSON. Les deux routes sont **publiques** (hors des groupes `Authenticate`).

## `src/http/handlers/feed.rs`
- L1 `use laravel::auth::Auth;` : l'extracteur qui laisse passer un invité (voir tâche 5).
- L2 `use laravel::inertia::{self, Page, props};` : de quoi fabriquer une page Inertia.
- L3 `use laravel::prelude::*;` : `Json`, `Response`, `Query`…
- L4 `use serde::Serialize;` : pour transformer une struct en JSON.
- L6-8 : `VideoResource` (la vue publique d'une vidéo, **sans e-mail**), `User` et notre module `feed` des requêtes.
- L10-13 `#[laravel::query] pub struct FeedQuery { cursor: Option<String> }` : décrit ce qu'on lit dans l'URL (`?cursor=…`). `#[laravel::query]` rend la lecture **indulgente** : un `?cursor=` vide devient `None`, sans erreur.
- L15-20 `FeedPage` : la forme de la réponse : `videos` (la liste) et `next_cursor` (`None` à la fin, donc `null` en JSON). `#[derive(Serialize)]` (L16) génère le code de conversion en JSON. Pas de `pub` : privée à ce fichier.
- L22 `pub async fn index(auth: Auth<User>, Query(query): Query<FeedQuery>) -> laravel::Result<Page>` : deux **extracteurs**. `Query(query)` **déstructure** : on sort la `FeedQuery` de son enveloppe.
- L23 `let page = build(&auth, query.cursor).await?;` : appelle le chemin commun L39. `&auth` : on **emprunte**. `query.cursor` est **déplacé** dans la fonction. Le `?` renvoie l'erreur à l'appelant.
- L25-28 : `inertia::render("Feed", props! { … })` : la page React `Feed` (tâche 7) reçoit les props `videos` et `next_cursor`, qui ont **exactement** les mêmes noms que le JSON.
- L31 `pub async fn json(...) -> laravel::Result<Response>` : pareil, mais renvoie du JSON. Type de retour `Response` (générique) car on modifie un en-tête.
- L35 `Json(page).with_header("cache-control", "private, no-store")` : `Json(page)` convertit en JSON ; `with_header` ajoute **`Cache-Control: private, no-store`** : aucun cache partagé (CDN, proxy) ne doit garder cette réponse, qui porte les cookies du visiteur. `Ok(...)` enveloppe le tout.
- L39 `async fn build(auth: &Auth<User>, cursor: Option<String>) -> laravel::Result<FeedPage>` : fonction **privée** (pas de `pub`) partagée par `index` et `json` : **un seul chemin** pour construire `{ videos, next_cursor }`.
- L40 `let viewer = auth.user().await?;` : l'utilisateur connecté ou `None` (sert à `VideoResource` pour décider si `failure_reason` est visible : jamais dans le fil public, car seules les vidéos prêtes y sont).
- L41 `let paginator = feed::recent(cursor).await?;` : la page de vidéos, auteurs chargés.
- L42 `let next_cursor = paginator.next_cursor();` : le curseur de la page suivante (`Option<String>`), `None` s'il n'y en a pas.
- L44-48 : on transforme chaque `Video` en `VideoResource`. `.items()` : la liste des vidéos de la page (empruntée). `.iter()` : un **itérateur** (on les parcourt une à une). `.map(|video| …)` : pour chacune, la **closure** `|video| …` construit la ressource avec `&video.user` (l'auteur chargé en L22). Comme `VideoResource::new` renvoie un `Result`, on obtient une suite de `Result`. `.collect::<laravel::Result<Vec<_>>>()?` les **rassemble** : soit un `Vec` de toutes les ressources, soit la **première erreur** (que `?` propage). `_` : « Rust, devine le type ».
- L50 `Ok(FeedPage { videos, next_cursor })` : struct remplie ; quand le champ et la variable portent le même nom, on peut n'écrire qu'une fois (**raccourci d'initialisation**).

## Les tests (`tests/feed.rs`, `tests/welcome.rs`)
- `the_feed_shows_only_visible_videos_newest_first` : 3 vidéos prêtes + 4 invisibles (en traitement, échouée, masquée, supprimée) : seules les 3 apparaissent, de la plus récente à la plus ancienne.
- `the_feed_is_paginated_by_ten` : 25 vidéos → pages de 10, 10, 5 ; `next_cursor` est `null` à la fin.
- `new_videos_do_not_cause_duplicates_or_gaps` : on lit la page 1, on crée 3 vidéos **plus récentes**, puis on lit la page 2 avec le curseur : aucun doublon, et les deux pages couvrent exactement les 20 plus anciennes. **C'est la preuve que le curseur bat les numéros de page.**
- `two_videos_with_the_same_timestamp_are_both_listed` : 12 vidéos au même instant, la frontière de page tombe au milieu : toutes sont listées, une fois chacune (grâce au départage par `id`).
- `an_invalid_cursor_returns_the_first_page_or_400` : texte au hasard, vide, base64 de pas-du-JSON, JSON de la mauvaise forme, **bonne forme mais mauvais types** (`"created_at":"not a date"`), valeurs nulles, texte géant : toujours 200 (première page) ou 400, jamais 500. La petite fonction `base64url` du test sert à fabriquer ces faux curseurs sans ajouter de dépendance.
- `the_feed_hides_the_author_email_and_is_not_publicly_cacheable` : l'e-mail de l'auteur n'apparaît ni dans le JSON ni dans la page ; `Cache-Control: private, no-store`.
- `the_feed_loads_authors_in_one_query` : avec `db::listen`, on compte les requêtes sur `users` pendant la lecture de 10 vidéos de 10 auteurs différents : **une seule**.
- `tests/welcome.rs` : `/` rend la page Inertia avec `videos` vide et `next_cursor` nul.
