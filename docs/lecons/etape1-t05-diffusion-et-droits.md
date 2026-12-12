# Leçon étape 1 – tâche 5 : diffuser une vidéo et décider qui a le droit de la voir

Objectif : trois routes **publiques** : la page `GET /videos/{public_id}`, le fichier vidéo `/stream` et l'affiche `/poster`. Une **policy** (une règle d'autorisation) décide qui voit quoi. Quand c'est refusé, la réponse est **toujours 404** (jamais 403, jamais une redirection vers `/login`) : on ne révèle même pas qu'une vidéo existe.

Rappels : **struct**, **`Option<T>`**, **`Result` / `?`**, **async/await**, **emprunt `&`**, **modules**. Nouveautés : une **policy** (`#[policy]`), une **closure** (petite fonction anonyme) passée en paramètre, un **pointeur de fonction** (`fn(...)`), la **sérialisation** (`Serialize`), `Option::is_some_and`.

## Les règles de visibilité
| Vidéo | Invité / autre utilisateur | Auteur | Admin |
| --- | --- | --- | --- |
| prête, ni masquée ni supprimée | voit | voit | voit |
| en traitement, échouée, masquée | 404 | voit la page | voit la page |
| supprimée | 404 | **404** | **404** |

Le fichier (`stream`, `poster`) n'existe que si `status == ready` : sinon 404 **pour tout le monde**, auteur compris.

## `src/lib.rs`
- L10 `pub mod policies;` : déclare le nouveau dossier `src/policies/`. Sans cette ligne, Rust l'ignore. `pub` : visible depuis `tests/`. *(modules)*

## `src/policies/mod.rs`
- L1 `mod video_policy;` : charge `video_policy.rs`, privé au module.
- L3 `pub use video_policy::VideoPolicy;` : **ré-exporte** la struct pour écrire `crate::policies::VideoPolicy`.

## `src/policies/video_policy.rs`
- L1 `use laravel::auth::policy;` : importe la macro d'attribut `#[policy]`.
- L3 `use crate::models::{User, Video};` : nos deux modèles.
- L5 `pub struct VideoPolicy;` : une **struct vide** (« unité »). Elle ne contient rien : elle sert seulement de nom pour ranger les règles.
- L7 `#[policy]` : le framework traite chaque fonction du bloc `impl` comme une « capacité » (`view`, `update`…). La fonction reste appelable normalement.
- L8 `impl VideoPolicy {` : le bloc des méthodes.
- L9-10 `///` : commentaire de documentation.
- L11 `pub fn view(user: Option<&User>, video: &Video) -> bool` : **`Option<&User>`** : `None` pour un invité, `Some(&utilisateur)` sinon. Avec `&User` seul, le framework refuserait les invités avant même d'appeler la fonction ; ici on veut qu'ils puissent voir les vidéos publiques. `&Video` : on **emprunte**, on ne prend pas possession. Renvoie `true` (autorisé) ou `false`.
- L12-14 `if video.deleted_at.is_some() { return false; }` : une vidéo supprimée n'est vue par personne. `return` sort tout de suite de la fonction. Ce test est **en premier** pour qu'il l'emporte sur « auteur » et « admin ».
- L16 : la **dernière expression** (pas de `;`) est la valeur renvoyée : `video.is_publicly_visible()` (prête, non masquée, non supprimée) **ou** (`||`, « ou » paresseux : le second membre n'est évalué que si le premier est faux) `user.is_some_and(|user| …)`. `is_some_and` renvoie `false` pour `None`, sinon appelle la **closure** `|user| user.is_admin || user.id == video.user_id` : admin, ou auteur (l'identifiant de l'utilisateur est celui de l'auteur de la vidéo). La closure **emprunte** `video` du contexte.

## `src/http/mod.rs`
- L3 `pub mod resources;` : nouveau dossier `src/http/resources/`.

## `src/http/resources/mod.rs`
- L1 `mod video_resource;` / L3 `pub use video_resource::{AuthorResource, VideoResource};` : même schéma que pour les policies.

## `src/http/resources/video_resource.rs` : ce que le navigateur reçoit
Une **ressource** est la « vue publique » d'un modèle : on choisit champ par champ ce qui sort. Rien d'automatique : donc **jamais l'e-mail** de l'auteur, par construction.
- L1-4 `use` : le prélude (pour la macro `route!`), `Uuid`, `Timestamp` (types du modèle), `Serialize` (de `serde`, pour convertir en JSON).
- L6 `use crate::http::handlers::videos;` : `route!` retrouve une URL à partir d'un **handler** (`videos::stream`), pas d'un texte : si la route change, l'URL suit.
- L7 : le modèle `Video`, `User`, et l'enum `VideoStatus`.
- L9-14 `AuthorResource { id, name }` : l'auteur **sans** e-mail. `#[derive(Debug, Serialize)]` (L10) génère automatiquement le code qui transforme la struct en JSON.
- L17-31 `VideoResource` : un champ par donnée envoyée à la page, tous `pub` (le fil de la tâche 6 les construira aussi). `Option<…>` : la valeur peut manquer (une vidéo en traitement n'a pas encore de durée).
- L22 `#[serde(skip_serializing_if = "Option::is_none")]` : si `failure_reason` vaut `None`, la **clé n'apparaît même pas** dans le JSON (pas de `null`). Les autres ne voient donc pas qu'un champ de ce nom existe.
- L33 `impl VideoResource {` : les méthodes de la struct.
- L35 `pub fn new(video: &Video, author: &User, viewer: Option<&User>) -> laravel::Result<Self>` : construit la ressource. L'auteur est un paramètre à part : lire `video.user` **panique** si la relation n'est pas chargée, donc l'appelant doit fournir l'auteur explicitement. `viewer` : celui qui regarde (la doc L34 dit qui voit la raison d'échec : l'auteur et les admins). `Result` car fabriquer une URL peut échouer. `Self` = `VideoResource`.
- L36 `let sees_reason = viewer.is_some_and(|viewer| viewer.is_admin || viewer.id == video.user_id);` : vrai seulement si quelqu'un regarde **et** que c'est un admin **ou** l'auteur. Les autres membres ne voient de toute façon pas la page d'une vidéo en échec (404), mais la ressource protège la raison par elle-même.
- L38 `Ok(Self { … })` : on renvoie la struct remplie.
- L39 `public_id: video.public_id,` : `Uuid` est **`Copy`** (copié à bas coût, pas déplacé), donc `video` reste utilisable.
- L40 `video.caption.clone()` : `String` n'est pas `Copy` ; on **clone** (copie) car on n'a qu'un `&Video` et on ne peut pas déplacer un champ hors d'une référence.
- L41 `status: video.status` : l'enum est `Copy`.
- L42-46 `failure_reason: if sees_reason { … } else { None },` (réparti sur cinq lignes par `cargo fmt`) : `if` est une **expression** : elle produit une valeur. L'auteur et les admins reçoivent la raison, les autres `None` (donc clé absente grâce à L22).
- L50-53 : l'auteur réduit à son `id` et son `name` (cloné).
- L54-55 `route!(videos::stream, video)?` : fabrique l'URL absolue du fichier à partir du handler et de la vidéo (la clé de route est `public_id`). Le `?` renvoie l'erreur à l'appelant. L'URL est construite avec l'hôte de la requête.
- L56 `created_at: video.created_at` : `Timestamp` est `Copy`.

## `src/http/handlers/videos.rs` (nouveautés)
- L1 `use laravel::auth::{Auth, Authenticated};` : `Auth<User>` ajouté. Contrairement à `Authenticated<User>` (qui redirige les invités), `Auth<User>` laisse passer un invité : `auth.user().await?` donne `Option<User>`.
- L9, L12, L13 : imports de `VideoResource`, `VideoStatus` et `VideoPolicy`.
- L68 `pub async fn show(auth: Auth<User>, mut video: Video) -> laravel::Result<Page>` : deux **extracteurs**. `video: Video` est chargée par **liaison de modèle** : le framework lit `{video:public_id}` de l'URL, cherche la ligne, et répond **404** si elle n'existe pas **ou** si le texte n'est pas un UUID (`/videos/abc`). `mut` car on va lui charger sa relation (L70).
- L69 `let viewer = authorize_view(&auth, &video).await?;` : vérifie le droit (404 sinon) et récupère l'utilisateur éventuel.
- L70 `video.load(Video::user).await?;` : charge l'auteur (une requête SQL) dans `video.user`.
- L72 `VideoResource::new(&video, &video.user, viewer.as_ref())?` : `&video.user` (la relation chargée se déréférence en `User`). `viewer.as_ref()` transforme `Option<User>` en `Option<&User>` **sans déplacer** la valeur.
- L74 `inertia::render("videos/Show", props! { "video" => resource })` : la page React (écrite à la tâche 7) reçoit la prop `video`.
- L77-79 `stream` : délègue à `serve`. `|paths| &paths.video` est une **closure** : « étant donné les chemins, donne celui de la vidéo ». `"video/mp4"` est le type de contenu.
- L81-83 `poster` : pareil avec `paths.poster` et `image/jpeg`.
- L86 `async fn authorize_view(auth: &Auth<User>, video: &Video) -> laravel::Result<Option<User>>` : fonction privée (pas de `pub`) partagée par les trois handlers.
- L87 `auth.user().await?` : l'utilisateur connecté, ou `None`.
- L89-91 `if !VideoPolicy::view(viewer.as_ref(), video) { return Err(laravel::abort(404)); }` : on appelle la policy comme une fonction ordinaire. Si `false` : **404**. On n'utilise pas `auth.authorize(…)` car il répondrait 403 (ce qui révèle que la vidéo existe). `!` = « non ».
- L93 `Ok(viewer)` : on rend l'utilisateur à l'appelant.
- L97-102 `serve(auth, video, file, content_type)` : `file: fn(&VideoPaths) -> &String` est un **pointeur de fonction** : on lui passe la closure des L78/L82 ; `&'static str` : un texte qui vit pour toute la durée du programme (un littéral).
- L103 : droit d'abord (404 sinon).
- L105-107 : pas `Ready` → 404 (même pour l'auteur : il n'y a pas encore de fichier fini).
- L110-114 : **en-tête de cache**. Vidéo publique : `public, max-age=3600` (les caches partagés, comme un CDN, peuvent la garder 1 h). Sinon (auteur ou admin regarde une vidéo masquée) : `private, no-store`, pour qu'**aucun cache partagé ne la resserve** ensuite à quelqu'un d'autre.
- L116 `VideoPaths::for_video(&video.public_id)` : les chemins **viennent seulement de là** (jamais du texte de l'URL).
- L117 `let disk = laravel::storage::disk(VIDEOS_DISK)?;` : ouvre le disque `videos` (le `?` propage une erreur de configuration).
- L119-122 : si le fichier n'existe pas sur le disque alors que la ligne est `ready`, on répond **404 tout de suite**. `disk.exists(chemin).await?` renvoie un `bool`, `!` le nie. `file(&paths)` appelle la closure qu'on nous a passée. Pourquoi avant de préparer la réponse ? Le framework aurait bien répondu 404 tout seul, mais en gardant notre en-tête `Cache-Control: public` : un cache aurait gardé ce 404 une heure. En sortant ici, l'en-tête n'est jamais ajouté.
- L124 `disk.response(file(&paths))?.content_type(content_type)` : `response(chemin)` prépare l'envoi **en ligne** (pas un téléchargement) : le framework gère lui-même les requêtes **Range** (206 partiel, 416 hors limites : l'avance rapide du lecteur vidéo), ajoute `X-Content-Type-Options: nosniff`, et lit le fichier par morceaux. `content_type(…)` fixe le type exact.
- L126 `Ok(response.with_header("cache-control", cache_control))` : ajoute l'en-tête de cache et renvoie la réponse. Le framework lit le fichier **après** le retour du handler.

## Le piège des cookies : `src/http/middleware/public_responses.rs`
Problème : les middlewares du framework `StartSession` (session) et `PreventRequestForgery` (CSRF) ajoutent un en-tête **`Set-Cookie`** à **chaque** réponse de la zone `web`, après le handler. Or notre flux et notre affiche sont `Cache-Control: public` : un cache partagé (CDN, proxy) les stocke **avec** le cookie de session de la première personne, et le sert aux suivantes. Ils pourraient alors prendre sa session (**détournement de session**). Solution : un petit middleware qui retire `Set-Cookie` de toute réponse `public`.
- L1 `use laravel::http::{Next, middleware};` : `Next` = « la suite de la chaîne » ; `middleware` = la macro d'attribut.
- L2 `use laravel::prelude::*;` : `Request`, `Response`.
- L3-8 `///` : documentation. Elle rappelle la contrainte d'ordre : il doit être **avant** (donc **autour** de) `StartSession`, car il ne voit les cookies qu'une fois la réponse revenue de ces middlewares.
- L9 `#[middleware]` : transforme la fonction en middleware utilisable par le framework.
- L10 `pub async fn strip_cookies_from_public_responses(request: Request, next: Next) -> Response` : reçoit la requête et `next`. Renvoie la réponse.
- L11 `let mut response = next.run(request).await;` : on laisse toute la suite s'exécuter (handler et middlewares intérieurs) et on récupère la réponse. `mut` : on va la modifier. La requête est **déplacée** dans `next.run` (ownership).
- L13-19 : `is_public` vaut `true` si **un** en-tête `Cache-Control` contient la directive `public`. `get_all` : tous les en-têtes de ce nom (il peut y en avoir plusieurs). `.iter().any(…)` : « existe-t-il un élément tel que… ». `to_str()` convertit en texte (peut échouer si ce n'est pas du texte : `is_ok_and` donne alors `false`). `split(',')` découpe `public, max-age=3600` en `public` et ` max-age=3600`; `trim()` retire les espaces ; `eq_ignore_ascii_case("public")` compare sans tenir compte de la casse. On compare la directive **entière** : `private` ou `public-ish` ne correspondent pas.
- L21-23 `if is_public { response.headers_mut().remove("set-cookie"); }` : `headers_mut()` donne accès modifiable aux en-têtes ; `remove` supprime **toutes** les valeurs `Set-Cookie`.
- L25 `response` : renvoyée (dernière expression, sans `;`).
- Les réponses non publiques (la page `/login`, les vidéos masquées en `private, no-store`) gardent leurs cookies : la connexion fonctionne toujours.

## `src/http/middleware/mod.rs`
- L2 `mod public_responses;` : charge le fichier. (On ne peut pas l'appeler `strip_cookies_from_public_responses` : la macro crée une fonction de ce nom, ce qui entrerait en conflit avec un module du même nom.)
- L8 `pub use public_responses::strip_cookies_from_public_responses;` : ré-exporte la fonction.

## `src/app.rs`
- L4 : importe aussi `strip_cookies_from_public_responses`.
- L26-27 : `web.prepend(strip_cookies_from_public_responses);` : `prepend` place le middleware **tout au début** du groupe `web` (avant `EncryptCookies`, `StartSession`, `PreventRequestForgery`). Au retour, la réponse repasse par eux dans l'ordre inverse : les cookies sont déjà ajoutés quand notre middleware, le dernier à la voir, les retire.

## `src/routes/web.rs`
- L17-25 : le groupe `Authenticate` ne garde que `dashboard`, `logout`, `/videos/create` et le `POST /videos`.
- L28-30 : les trois routes de lecture sont **hors** du groupe, donc publiques : un invité n'est plus redirigé vers `/login`. C'est la policy qui refuse (en 404). `/videos/create` reste joignable : une route **statique** l'emporte sur une route à paramètre, et `create` n'est de toute façon pas un UUID (le test le prouve).

## `tests/video_show.rs`
Écrits **avant** le code : on les a vus échouer (10 sur 12), puis passer.
- L6-7 : les deux valeurs de `Cache-Control` en constantes.
- L11-19 `seed` : crée une vidéo d'un auteur avec l'état voulu (`state: fn() -> VideoFactory`, par exemple `|| Video::factory().ready().hidden()`) et, si demandé, écrit sur le **faux disque** (`storage::fake`) une « vidéo » de 1 000 octets et une affiche. Aucun vrai ffmpeg.
- L21-31 : trois petites fonctions qui fabriquent les URLs.
- L33-35 `admin` : un utilisateur dont `is_admin` vaut `true`.
- L37-68 `anyone_can_watch_a_ready_video` : invité : page 200 avec `public_id`, `status`, nom de l'auteur, et URLs finissant par `/stream` et `/poster` (L50-51 : `satisfies` car l'hôte dépend de la configuration) ; flux : `video/mp4`, `nosniff`, cache public ; affiche : `image/jpeg`.
- L70-90 `range_requests_return_partial_content` : `Range: bytes=0-99` → 206, `content-range: bytes 0-99/1000`, 100 octets (L82) ; `bytes=999999999-` → 416. (L76-77 : on garde la réponse dans une variable, car `text()` en a besoin ensuite.)
- L92-118 `processing_hidden_and_deleted_videos_are_404_for_others` : les trois états × page, flux, affiche × (autre utilisateur **et** invité) : toujours 404.
- L120-150 `the_author_sees_their_processing_and_failed_video` : l'auteur voit la page ; `failure_reason` seulement pour la vidéo échouée ; flux et affiche 404 tant que pas prête.
- L152-172 `admins_can_see_hidden_videos` : l'admin voit la page masquée, et reçoit `private, no-store` sur flux et affiche.
- L174-192 : même chose pour l'**auteur** d'une vidéo masquée.
- L194-208 : supprimée = 404 pour l'auteur **et** l'admin.
- L210-231 `failure_reason_is_for_the_author_and_admins` : l'admin voit une vidéo échouée **avec** la raison (`unreadable video`) ; un autre membre reçoit un 404, donc rien à divulguer.
- L232-256 `the_page_never_exposes_the_author_email` : la page entière (HTML + props partagées) ne contient jamais l'e-mail de l'auteur (`assert_dont_see`), ni `video.author.email`, ni `video.user`. On l'a testé en étant connecté **et** invité.
- L257-276 : identifiant inconnu ou mal formé (`not-a-uuid`, `12345`) : 404, pas 500.
- L278-288 : vidéo `ready` mais sans fichier sur le disque : 404.
- L290-330 `public_stream_and_poster_never_carry_cookies` : flux (200 et 206 avec `Range`) et affiche d'une vidéo publique : `cache-control` public **et aucun** `set-cookie`, en invité et connecté (`assert_header_missing`).
- L331-334 `ordinary_pages_still_send_their_cookies` : `/login` envoie toujours ses cookies (le retrait ne vise que le `public`).
- L336-350 `a_missing_file_404_is_not_publicly_cacheable` : le 404 d'un fichier manquant ne contient pas la directive `public`.
- L352-360 : `/videos/create` n'est pas avalée par la route `{video:public_id}` : 200 connecté, redirection vers `/login` en invité.

## À retenir
- **Refuser par 404**, pas 403 : on ne dit pas à un inconnu qu'une vidéo existe.
- Une **ressource** choisit champ par champ ce qui sort : c'est ce qui protège l'e-mail, pas la bonne volonté.
- **Cache** : `public` seulement pour ce que tout le monde peut voir ; `private, no-store` dès qu'un droit particulier est en jeu.
- Les chemins de fichiers viennent d'une seule fonction (`VideoPaths`), jamais de l'URL.
- Une closure `|x| …` est une petite fonction sans nom ; un `fn(…)` est un pointeur vers une fonction ou une closure qui ne capture rien.
