# Reels v1 — design

Date : 2026-12-09 · Statut : brouillon, en attente de validation

## 1. Intention

Transformer mon-app en une petite plateforme de **vidéos courtes verticales** (« reels »),
dans le genre des plateformes actuelles mais **avec notre propre identité** (nom, style,
textes) — on s'inspire des patterns d'architecture, on ne copie aucune application.

Pourquoi : l'utilisateur veut un vrai produit de streaming, et apprend Rust en le
construisant. Le travail doit donc aussi être **pédagogique** : chaque morceau de code
livré est expliqué ligne par ligne.

Contexte imposé :
- un **petit serveur** (RAM limitée) : pas de réencodage vidéo en v1 ;
- vidéos de **15 Mo maximum** ;
- stockage **permanent** : une vidéo n'est jamais supprimée automatiquement, seulement
  par son auteur ou par un modérateur ;
- exigences de qualité : sécurité standard (OWASP), maintenabilité, prêt à grandir,
  fonctions et composants réutilisables, architecture claire, **TDD**.

## 2. Objectifs, non-objectifs, anti-objectifs

**Objectifs v1**
1. Un utilisateur connecté publie une vidéo (≤ 15 Mo) avec une légende.
2. La vidéo est vérifiée et préparée en arrière-plan (option A, « traitement léger »).
3. Tout le monde, même sans compte, regarde un fil vertical de vidéos prêtes, avec
   défilement infini, lecture automatique (muette) et vidéo suivante préchargée.
4. Page vidéo seule (lien partageable) et page profil (vidéos d'un auteur).
5. Like, commentaire, abonnement ; fil « Abonnements ».
6. L'auteur supprime sa vidéo ; tout utilisateur connecté signale une vidéo ;
   un administrateur masque / rétablit / supprime.
7. Limites anti-abus (débit et quota de stockage).

**Non-objectifs v1** (prévus en v2 ou plus tard) : fil « Pour toi » avec score,
hashtags et recherche, comptage des vues et temps de visionnage, notifications,
export / suppression de compte (RGPD), vérification d'e-mail, réencodage des formats
non H.264, HLS, S3/CDN, domaine séparé pour les médias, brouillons, sons, montage,
messages privés, sauvegarde automatique hors serveur.

**Anti-objectifs** (ce qui serait un échec même si « ça marche ») :
- copier le nom, le logo, les textes ou l'apparence d'une plateforme existante ;
- servir un fichier envoyé par un utilisateur sans contrôle (type, en-têtes, droits) ;
- perdre une vidéo à cause d'un redémarrage, d'un `down` ou d'une mise à jour ;
- un traitement qui fait tomber le serveur (RAM / CPU) ;
- du code impossible à expliquer simplement : pas de magie, pas de duplication.

## 3. Contraintes techniques

- Stack existante, inchangée : laravel-rust 0.3 (Axum/Tokio), PostgreSQL 17,
  Inertia + React + TypeScript + Tailwind, worker de jobs, scheduler, Docker
  (`docker-compose.prod.yml`). Aucune nouvelle technologie (seul ajout : un processus
  `media-worker` de la même application, voir 6 bis).
- Le framework fournit déjà tout le nécessaire (vérifié dans ses sources) :
  - upload multipart **écrit dans un fichier temporaire** (pas en RAM), limite 16 Mo par
    défaut (`LimitUploads`), réponse 413 au-delà ;
  - validation `mimes(...)` sur le **contenu réel** du fichier et `max_kilobytes(n)` ;
  - disques de stockage (`LocalDisk`), chemins relatifs protégés contre `..` ;
  - réponse fichier avec **Range (206/416)**, `nosniff`, `CSP sandbox`
    (`storage::disk(..)?.response(path)`) ;
  - jobs avec `tries`, `backoff`, `timeout` ; `Process` avec timeout et **faux processus
    pour les tests** ; `Throttle` ; policies ; `cursor_paginate` ; `storage::fake` ;
    `Attachment` pour simuler un upload en test.
- Nouveau binaire système : **ffmpeg / ffprobe**, installé dans l'image Docker. En dev
  Windows, les tests n'en ont pas besoin (processus simulés) ; un test d'intégration
  optionnel l'utilise s'il est présent.
- Les vidéos vivent sur un **volume Docker dédié** `media`, séparé de celui de Postgres.

## 4. Approches considérées

| | Approche | Pour | Contre |
|---|---|---|---|
| **A** ✅ | Traitement léger : `ffprobe` valide, `ffmpeg -c copy` remet en MP4 *faststart* sans réencoder, image d'aperçu | ~1 s par vidéo, très peu de RAM ; validation solide ; lecture rapide | refuse les vidéos non H.264 (rares sur téléphone) |
| B | Réencodage systématique en 720p | accepte tout, format uniforme | 10–30 s de CPU/RAM par vidéo : trop lourd pour le serveur actuel |
| C | Aucun traitement | le plus simple | pas d'aperçu, lecture lente, sécurité plus faible |

**Choix de l'utilisateur : A.** B pourra être ajouté en v2 pour les formats refusés,
dans le même job, sans changer le reste.

## 5. Ce qui est décidé

### 5.1 Parcours d'une vidéo

```
navigateur ──POST /videos (multipart: video, caption)──▶ handler
  1. Throttle + quota + validation (mimes mp4/mov, ≤ 15 360 Ko, légende ≤ 300)
  2. copie du fichier temporaire vers disque "videos" : {uuid}/upload
  3. ligne videos(status = processing)  → job ProcessVideo dispatché
  4. redirection vers la page de la vidéo (« en préparation… »)

worker ── ProcessVideo { video_id } (tries 3, backoff, timeout 2 min)
  1. ffprobe (timeout 30 s) → JSON → ProbeReport (fonction pure)
  2. règles (fonction pure) : 1 flux vidéo H.264, 0–1 flux audio AAC,
     durée ≤ 90 s, côtés ≤ 1920 px  → sinon status = failed + raison, fichier supprimé
  3. ffmpeg -c copy -movflags +faststart -map_metadata -1 → {uuid}/video.mp4
     (-map_metadata -1 retire aussi la géolocalisation des téléphones)
  4. ffmpeg -ss <min(1 s, durée/2)> -frames:v 1 → {uuid}/poster.jpg
  5. durée, largeur, hauteur, taille enregistrées ; status = ready ; upload supprimé
```

États : `processing → ready | failed`. Une vidéo n'apparaît dans les fils que si
`status = ready`, `hidden_at IS NULL` et `deleted_at IS NULL`.

### 5.2 Base de données (nouvelles migrations)

- `users` : + `is_admin boolean not null default false`.
- `videos` : `id` (bigint interne), `public_id uuid unique` (utilisé dans les URL et
  comme dossier de stockage), `user_id` → users (restrict, voir 6 bis), `caption varchar(300)`,
  `status enum(processing, ready, failed)`, `failure_reason text null`,
  `duration_ms`, `width`, `height`, `size_bytes` (null tant que pas prête),
  `like_count`, `comment_count` (≥ 0, check), `hidden_at null`, `deleted_at null`,
  timestamps. Index `(status, created_at, id)` pour le fil et `(user_id, created_at)`.
- `likes` : `(user_id, video_id)` clé unique, `created_at`. Index `video_id`.
- `comments` : `id`, `video_id`, `user_id`, `body varchar(500)`, `deleted_at null`,
  timestamps. Index `(video_id, created_at)`.
- `follows` : `(follower_id, followee_id)` unique, check `follower_id <> followee_id`,
  `created_at`. Index `followee_id`.
- `reports` : `id`, `video_id`, `reporter_id`, `reason enum(spam, violence, sexual,
  harassment, other)`, `status enum(open, resolved)`, timestamps ;
  unique `(reporter_id, video_id)`.

Compteurs : `like_count` / `comment_count` mis à jour **dans la même transaction** que
l'insertion ou la suppression (insertion idempotente : on n'incrémente que si une ligne a
vraiment été créée).

### 5.3 Stockage et diffusion

- Disque `videos` = `LocalDisk::new("storage/app/videos")`, monté sur le volume Docker
  `media`. Disposition : `{public_id}/upload`, `{public_id}/video.mp4`,
  `{public_id}/poster.jpg`. **Jamais** le nom de fichier du client.
- Un seul module connaît cette disposition (`VideoPaths`) ; le reste du code l'appelle.
  Le passage à S3 plus tard ne touchera que la configuration du disque.
- Les fichiers ne sont **pas** servis en statique : `GET /videos/{public_id}/stream` et
  `GET /videos/{public_id}/poster` relisent la ligne en base, vérifient qu'elle est
  visible, puis renvoient `disk.response(..)` (Range, `nosniff`, `CSP sandbox`) avec
  `Cache-Control: public, max-age=3600`. Vidéo invisible → 404 (sauf auteur et
  admins, voir 6 bis).

### 5.4 Routes

| Méthode | Chemin | Qui | Rôle |
|---|---|---|---|
| GET | `/` | tous | fil « Récents » (page Inertia, 1re page) |
| GET | `/feed?cursor=` | tous | page suivante du fil (JSON) |
| GET | `/following` | connecté | fil « Abonnements » |
| GET | `/following/feed?cursor=` | connecté | page suivante (JSON) |
| GET | `/videos/create` | connecté | formulaire d'envoi |
| POST | `/videos` | connecté | envoi (Throttle 10/heure, quota) |
| GET | `/videos/{public_id}` | tous | page vidéo (OpenGraph basique) |
| GET | `/videos/{public_id}/stream` | tous | fichier MP4 (Range) |
| GET | `/videos/{public_id}/poster` | tous | image d'aperçu |
| DELETE | `/videos/{public_id}` | auteur, admin | suppression (soft) |
| POST / DELETE | `/videos/{public_id}/like` | connecté | like / unlike (idempotent, 60/min) |
| GET | `/videos/{public_id}/comments?cursor=` | tous | commentaires (JSON) |
| POST | `/videos/{public_id}/comments` | connecté | commenter (10/min) |
| DELETE | `/comments/{id}` | auteur du commentaire, auteur de la vidéo, admin | supprimer |
| POST / DELETE | `/users/{id}/follow` | connecté | s'abonner / se désabonner (30/min) |
| GET | `/users/{id}` | tous | profil + ses vidéos |
| POST | `/videos/{public_id}/report` | connecté | signaler (une fois par vidéo) |
| GET | `/admin/reports` | admin | file des signalements |
| POST | `/admin/videos/{public_id}/hide` · `/restore` | admin | masquer / rétablir |

Le « Bonjour » de l'actuel dashboard devient le lien vers son propre profil.

### 5.5 Architecture du code (réutilisable et testable)

```
src/media/            ← cœur métier vidéo, sans HTTP
  probe.rs            ProbeReport::from_ffprobe_json(&str) -> Result<ProbeReport>   (pur)
  rules.rs            MediaRules::check(&ProbeReport) -> Result<(), Rejection>     (pur)
  paths.rs            VideoPaths { upload, video, poster }  pour un public_id
  ffmpeg.rs           probe(path), remux_faststart(src, dst), extract_poster(src, dst, at)
                      (fines enveloppes de laravel::process, simulables en test)
src/jobs/process_video.rs     orchestre media/* — aucune logique métier propre
src/models/           Video, Like, Comment, Follow, Report (+ factories)
src/policies/         VideoPolicy, CommentPolicy, AdminPolicy
src/http/handlers/    un fichier par ressource, handlers courts
src/http/requests/    structures d'entrée validées (#[laravel::input])
src/queries/feed.rs   requêtes de fil réutilisées par « Récents », « Abonnements », profil
resources/js/components/  VideoPlayer, VideoFeed, VideoCard, LikeButton,
                          CommentList, FollowButton, UploadForm, ReportButton
resources/js/hooks/       useInView (IntersectionObserver), useCursorFeed (pagination)
```

Règles : les fonctions pures (`probe`, `rules`, calcul du moment de l'aperçu) portent
la logique et sont testées unitairement ; handlers et job ne font qu'assembler.
Chaque accès à un objet passe par une policy ou une requête filtrée par propriétaire.

### 5.6 Sécurité (OWASP, niveau standard)

- Upload : authentifié, Throttle, quota **500 Mo par utilisateur** et 20 vidéos/jour,
  type vérifié sur le contenu (`mimes`) **et** par `ffprobe`, nom régénéré, taille
  bornée par le framework (413) et par la validation (422).
- ffmpeg : arguments sans shell, timeout, `-protocol_whitelist file`, un seul job à la
  fois sur la file `media`, échec propre (status `failed`).
- Diffusion : type de contenu choisi par le serveur, `nosniff`, `CSP sandbox`, jamais de
  HTML/SVG utilisateur, 404 pour une vidéo masquée, supprimée ou pas prête.
- Autorisations : policies + tests à **deux comptes** (A ne peut pas supprimer la vidéo
  ou le commentaire de B, un non-admin n'accède pas à `/admin`).
- CSRF : protection de session existante du framework, aucun changement d'état en GET.
- Légendes et commentaires : longueur bornée, affichés comme texte (React échappe).

### 5.7 Interface

Défilement vertical plein écran avec aimantation (`scroll-snap`), une vidéo à la fois ;
seules la vidéo courante et ses voisines ont un `<video>` ; lecture auto muette quand
visible, pause sinon ; bouton son ; préchargement de la suivante ; nouvelle page de fil
demandée à 3 vidéos de la fin. Colonne d'actions : like (mise à jour immédiate de
l'écran), commentaires (panneau), partage (copier le lien), signaler. Nom de la
plateforme, couleurs et logo : à choisir par l'utilisateur (provisoirement « mon-app »).

### 5.8 Exploitation

- `docker-compose.prod.yml` : volume `media` monté sur `/app/storage/app/videos` pour
  app et worker ; ffmpeg ajouté à l'image ; le worker écoute aussi la file `media`.
- README : commandes de sauvegarde manuelle (pg_dump + archive du volume `media`) et
  de vérification de l'espace disque. L'automatisation est hors v1.
- Suppression : `deleted_at` immédiat (disparaît partout) ; un job du scheduler efface
  les fichiers **7 jours** après, pour permettre une restauration en cas d'erreur.

## 6. Découpage de la v1

1. **Tranche verticale** : migrations videos, disque, upload, job ProcessVideo, fil
   « Récents », lecteur, page vidéo, stream/poster.
2. **Social** : likes, commentaires, abonnements, fil « Abonnements », profil.
3. **Sûreté** : suppression, signalement, administration, quotas, purge planifiée.

Chaque étape : tests écrits avant le code, relecture, puis **explication ligne par
ligne** en français dans `docs/lecons/` et résumé dans la conversation.

## 6 bis. Précisions issues de la relecture « constructeur » (mes choix)

1. **Un seul ffmpeg à la fois** : un service `media-worker` (même image, même code)
   lance `queue:work` sur la seule file `media`, concurrence 1. Si la commande ne
   permet pas de choisir la file ou la concurrence, le job prend un verrou
   `pg_advisory_lock` pendant ffmpeg. Ce n'est pas un nouveau type de service, juste un
   processus de plus de l'application.
2. **Quota** : `size_bytes` reçoit la taille de l'envoi dès l'insertion (puis la taille
   finale). Comptent dans les 500 Mo toutes les vidéos dont les fichiers existent encore
   (en préparation, prêtes, masquées, supprimées depuis moins de 7 jours). Une vidéo
   `failed` n'a plus de fichier et ne compte pas en octets. La limite 20/jour compte
   toutes les lignes créées, échecs compris.
3. **Suppression pendant le traitement** : le job vérifie `deleted_at` au début et avant
   de passer `ready` ; si la vidéo est supprimée, il s'arrête sans erreur. « Rétablir »
   concerne uniquement les vidéos masquées. Pas d'annulation de suppression en v1 (un
   admin peut le faire en SQL pendant les 7 jours). Après la purge, la ligne reste avec
   `purged_at`.
4. **Visibilité** : l'auteur et les admins voient la page, le flux et l'aperçu de leurs
   vidéos en préparation, échouées (avec la raison) ou masquées ; sur son profil,
   l'auteur les voit avec un badge. Les autres reçoivent 404.
5. **Modération** : `/admin/reports` liste les signalements ouverts groupés par vidéo,
   avec trois actions : masquer (résout ses signalements), ignorer (résout sans masquer),
   supprimer. Commande `user:make-admin {email}` pour nommer un admin.
6. **Docker** : le dossier `storage/app/videos` est créé dans l'image avec le
   propriétaire `app` (uid 10001) avant le montage du volume. La purge est un job
   dispatché par le scheduler et exécuté par le worker : app, worker et media-worker
   montent le volume, pas le scheduler.
7. **Comptes** : pas de suppression de compte en v1, donc `videos.user_id` en
   `ON DELETE RESTRICT` pour ne jamais orpheliner de fichiers. `comment_count` diminue
   lors de la suppression (soft) d'un commentaire.
8. **Visiteur non connecté** : like, commentaire, abonnement et signalement renvoient
   vers `/login`, puis vers la page d'origine si le framework le permet, sinon vers le
   fil.
9. **Nom affiché** : le champ `name` existant est le nom public ; l'e-mail n'est jamais
   exposé.
10. **Cache** : flux et aperçu en `Cache-Control: public, max-age=3600` (pas
    `immutable`), pour qu'une vidéo masquée disparaisse des navigateurs en une heure au
    plus.

11. **Vidéos HEVC (iPhone par défaut)** — *décision de l'utilisateur* : refusées en v1
    avec un message clair, en français, affiché sur la page de la vidéo échouée :
    le format n'est pas pris en charge, et la marche à suivre sur iPhone
    (Réglages › Appareil photo › Formats › « Le plus compatible »). Le réencodage du
    HEVC est le premier élément de la v2. À tester avec un vrai iPhone : le navigateur
    peut convertir la vidéo à l'envoi.

## 7. Laissé au constructeur

Noms internes exacts, découpage fin des composants React, textes de l'interface,
valeurs de backoff, forme exacte des réponses JSON du fil, style Tailwind dans
l'esprit du dashboard actuel.

## 8. Mes choix (à vérifier par l'utilisateur)

- Tout utilisateur connecté publie ; tout le monde regarde, même sans compte.
- Durée max 90 s, côtés ≤ 1920 px, légende ≤ 300, commentaire ≤ 500.
- Quota 500 Mo et 20 vidéos/jour par utilisateur ; débits ci-dessus.
- Profil identifié par l'id utilisateur (`/users/{id}`) ; pseudo unique en v2.
- Admin = colonne `is_admin`, positionnée à la main (commande ou SQL).
- Purge des fichiers 7 jours après suppression.
- Masquage **manuel** par un admin (pas de masquage automatique après N signalements en v1).
