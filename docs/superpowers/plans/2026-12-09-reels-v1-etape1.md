# Reels v1 — Étape 1 (tranche verticale) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un utilisateur connecté envoie une vidéo ≤ 15 Mo, le worker la vérifie et la prépare (option A), et tout le monde la regarde dans un fil vertical paginé.

**Architecture:** Le cœur vidéo (`src/media/`) est fait de fonctions pures testées unitairement (lecture du rapport ffprobe, règles d'acceptation, chemins), plus de fines enveloppes autour de `laravel::process` pour ffprobe/ffmpeg. Le job `ProcessVideo` orchestre ces briques ; les handlers HTTP sont courts et délèguent aux requêtes (`src/queries/`) et aux policies. Le front est fait de composants React réutilisables (`resources/js/components/`) et de hooks (`resources/js/hooks/`).

**Tech Stack:** Rust · laravel-rust 0.3 (Axum/Tokio) · PostgreSQL 17 · Inertia + React 19 + TypeScript + Tailwind 4 · ffmpeg/ffprobe · Docker Compose.

**Spec:** `docs/superpowers/specs/2026-12-09-reels-v1-design.md` (sections 5.1–5.8, 6 étape 1, 6 bis). Les étapes 2 (social) et 3 (sûreté) auront chacune leur plan, écrit après la fin de celle-ci.

## Global Constraints

- Ne jamais ouvrir ni afficher `.env` ou `.env.docker`.
- PowerShell : préfixer `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.laravel\bin;" + $env:Path` avant `cargo`.
- Le framework est la référence : lire `C:\Users\-\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\laravel-rust-0.3.0\docs\*.md` (uploads : `requests.md`, `validation.md` ; stockage : `filesystem.md` ; processus : `processes.md` ; jobs : `queues.md` ; pagination : `pagination.md` ; policies : `authorization.md` ; routes : `routing.md`, `models.md` ; tests : `testing.md`). Aucune nouvelle dépendance Rust ou npm sans nécessité ; justifier toute addition dans le rapport.
- Taille max : **15 360 Ko** (`max_kilobytes(15360)`), types acceptés à l'envoi : `video/mp4`, `video/quicktime` (vérifiés sur le contenu).
- Règles ffprobe : exactement **1** flux vidéo `h264` ; **0 ou 1** flux audio `aac` ; durée **≤ 90 s** ; largeur et hauteur **≤ 1920** px.
- Légende : **≤ 300** caractères, facultative.
- Quota par utilisateur : **500 Mo** (524 288 000 octets) et **20 vidéos / 24 h** ; débit d'envoi `Throttle::per_hour(10).bucket("video-uploads")`.
- États : `processing`, `ready`, `failed`. Visible publiquement ⇔ `status = ready AND hidden_at IS NULL AND deleted_at IS NULL`.
- Disque `videos` → `storage/app/videos` ; fichiers `{public_id}/upload`, `{public_id}/video.mp4`, `{public_id}/poster.jpg`. Jamais le nom de fichier du client.
- Flux et aperçu : `Cache-Control: public, max-age=3600`.
- ffmpeg/ffprobe : arguments sans shell, `-protocol_whitelist file`, timeout ffprobe **30 s**, ffmpeg **60 s** ; job `#[job(tries = 3, backoff = [10.seconds(), 1.minutes()], timeout = 3.minutes(), queue = "media")]`.
- Message d'échec HEVC (texte exact) : `Ce format vidéo (HEVC) n'est pas encore pris en charge. Sur iPhone : Réglages › Appareil photo › Formats › « Le plus compatible », puis filme à nouveau.`
- Textes d'interface en français ; aucune marque, logo ou texte d'une plateforme existante.
- TDD : chaque test est écrit et vu échouer avant le code. Tests Rust : `#[laravel::test] async fn …(app: Application)` comme dans `tests/auth.rs`. Pas de vrai ffmpeg dans `cargo test` : utiliser `process::fake` (le vrai ffmpeg est vérifié dans Docker, tâche 8).
- Pas de commit tant que la tâche n'est pas relue ; le contrôleur committe (le dépôt est sur `main`, public).
- **Pédagogie** : chaque tâche se termine par `docs/lecons/etape1-tNN-<sujet>.md` (français, pour un débutant en Rust) qui explique **chaque ligne** des fichiers Rust/TS créés, en citant le numéro de ligne, et relie aux notions de la leçon 1 (struct, Result/`?`, async, ownership/`&`, modules).

## Review Focus

1. Fichier renommé (`.mp4` qui contient du texte, ou une image) → 422 à l'envoi, rien n'est stocké (test tâche 4).
2. Vidéo HEVC ou durée > 90 s → `failed` avec raison lisible, fichier `upload` supprimé, quota libéré (tests tâche 3).
3. Accès direct à `/videos/{id}/stream` d'une vidéo pas prête, masquée ou supprimée par un tiers → 404 ; l'auteur, lui, y accède (test tâche 5).
4. Défilement du fil pendant que de nouvelles vidéos arrivent → aucune vidéo en double ni sautée entre deux pages (test tâche 6).
5. Requête `Range: bytes=0-99` sur le flux → 206 avec exactement 100 octets ; plage hors fichier → 416 (test tâche 5).

---

### Task 1: Cœur vidéo pur (`src/media/`)

**Files:**
- Create: `src/media/mod.rs`, `src/media/probe.rs`, `src/media/rules.rs`
- Modify: `src/lib.rs` (ajouter `pub mod media;`)
- Test: `tests/media_core.rs`, fixtures `tests/fixtures/ffprobe/{h264_portrait.json,hevc.json,two_video_streams.json,too_long.json,no_audio.json,opus_audio.json,garbage.txt}`

**Interfaces:**
- Produces:
  - `pub struct ProbeReport { pub duration_ms: u64, pub width: u32, pub height: u32, pub video_codecs: Vec<String>, pub audio_codecs: Vec<String> }`
  - `impl ProbeReport { pub fn from_ffprobe_json(json: &str) -> Result<ProbeReport, ProbeError> }` (lit `format.duration` et `streams[].codec_type/codec_name/width/height` de `ffprobe -print_format json -show_format -show_streams`)
  - `pub enum ProbeError { InvalidJson, MissingDuration, NoVideoStream }` + `Display`
  - `pub enum Rejection { UnsupportedVideoCodec(String), UnsupportedAudioCodec(String), TooManyStreams, TooLong { duration_ms: u64 }, TooLarge { width: u32, height: u32 } }`
  - `impl Rejection { pub fn user_message(&self) -> String }` — HEVC (`hevc`/`h265`) renvoie le message exact des Global Constraints.
  - `pub fn check(report: &ProbeReport) -> Result<(), Rejection>` dans `media::rules`, avec `pub const MAX_DURATION_MS: u64 = 90_000; pub const MAX_SIDE_PX: u32 = 1920;`
  - `pub fn poster_time_ms(duration_ms: u64) -> u64` = `min(1000, duration_ms / 2)`

- [ ] **Step 1: Écrire les tests qui échouent** dans `tests/media_core.rs` (tests synchrones `#[test]`, fixtures lues avec `include_str!`) :
  - `parses_h264_portrait` : 1080×1920, durée 12 500 ms, `video_codecs == ["h264"]`, `audio_codecs == ["aac"]`.
  - `rejects_invalid_json` : `garbage.txt` → `Err(ProbeError::InvalidJson)`.
  - `accepts_h264_aac` / `accepts_h264_without_audio` → `Ok(())`.
  - `rejects_hevc_with_iphone_message` : `Err(UnsupportedVideoCodec("hevc"))` et `user_message()` égal au texte exact.
  - `rejects_opus_audio`, `rejects_two_video_streams`, `rejects_91_seconds` (`TooLong { duration_ms: 91_000 }`), `accepts_exactly_90_seconds`, `rejects_side_over_1920` (2160×3840).
  - `poster_time_is_one_second_or_half` : `poster_time_ms(12_500) == 1000`, `poster_time_ms(800) == 400`, `poster_time_ms(0) == 0`.
- [ ] **Step 2:** `cargo test --test media_core` → échec de compilation (module absent).
- [ ] **Step 3:** Implémenter `probe.rs` (désérialisation `serde_json`, déjà disponible via le framework — vérifier, sinon `serde_json` est la seule dépendance autorisée) et `rules.rs`.
- [ ] **Step 4:** `cargo test --test media_core` → tous PASS ; `cargo test` → les 10 tests existants passent toujours.
- [ ] **Step 5:** Écrire `docs/lecons/etape1-t01-coeur-video.md`.

### Task 2: Schéma, modèle `Video`, disque et chemins

**Files:**
- Create: `database/migrations/2026_12_09_000001_add_is_admin_to_users_table.rs`, `database/migrations/2026_12_09_000002_create_videos_table.rs`, `src/models/video.rs`, `src/media/paths.rs`, `src/config/filesystems.rs`
- Modify: `src/models/mod.rs`, `src/models/user.rs` (`is_admin: bool`, `#[has_many] videos`), `src/config/mod.rs`, `src/media/mod.rs`
- Test: `tests/videos_model.rs`

**Interfaces:**
- Consumes: rien.
- Produces:
  - Table `videos` : `id` bigint, `public_id` uuid unique, `user_id` → users **restrict on delete**, `caption` varchar(300) nullable, `status` enum(`processing`,`ready`,`failed`) défaut `processing`, `failure_reason` text nullable, `duration_ms`/`width`/`height` nullable, `size_bytes` bigint non null (taille d'envoi, puis finale), `like_count`/`comment_count` integer défaut 0 avec checks `>= 0`, `hidden_at`/`deleted_at`/`purged_at` timestamp nullable, timestamps ; index `(status, created_at, id)` et `(user_id, created_at)`.
  - `users.is_admin` boolean défaut false.
  - `pub struct Video { … }` (#[model], route key `public_id`), `VideoStatus` enum (`Processing`, `Ready`, `Failed`), `VideoFactory` avec états `.ready()`, `.failed()`, `.hidden()`, `.deleted()`.
  - `impl Video { pub fn is_publicly_visible(&self) -> bool }`
  - `pub struct VideoPaths { pub upload: String, pub video: String, pub poster: String }` ; `impl VideoPaths { pub fn for_video(public_id: &Uuid) -> VideoPaths }` (chemins relatifs au disque, ex. `"{id}/video.mp4"`).
  - `pub const VIDEOS_DISK: &str = "videos";` (dans `media::paths`), disque `LocalDisk::new("storage/app/videos")`.

- [ ] **Step 1: Tests qui échouent** (`tests/videos_model.rs`) :
  - `a_new_video_is_processing_and_not_visible` (factory par défaut).
  - `a_ready_video_is_visible` ; `hidden_or_deleted_ready_videos_are_not_visible`.
  - `public_ids_are_unique_uuids` (deux vidéos, `public_id` différents).
  - `paths_never_use_client_names` : `VideoPaths::for_video(&id).video == format!("{id}/video.mp4")`, idem `upload` et `poster`.
  - `a_user_with_videos_cannot_be_deleted` : supprimer l'utilisateur renvoie une erreur (restrict).
  - `the_videos_disk_is_configured` : `storage::disk("videos")` est `Ok`.
- [ ] **Step 2:** `cargo test --test videos_model` → FAIL.
- [ ] **Step 3:** Migrations, modèle, factory, `paths.rs`, disque.
- [ ] **Step 4:** `cargo test` → tout PASS.
- [ ] **Step 5:** `docs/lecons/etape1-t02-schema-et-modele.md`.

### Task 3: Enveloppes ffmpeg et job `ProcessVideo`

**Files:**
- Create: `src/media/ffmpeg.rs`, `src/jobs/process_video.rs`
- Modify: `src/jobs/mod.rs`, `src/media/mod.rs`
- Test: `tests/process_video.rs`

**Interfaces:**
- Consumes: `ProbeReport::from_ffprobe_json`, `rules::check`, `Rejection::user_message`, `poster_time_ms` (tâche 1) ; `Video`, `VideoPaths`, `VIDEOS_DISK` (tâche 2).
- Produces:
  - `pub async fn probe(path: &Path) -> laravel::Result<String>` (stdout JSON ; `ffprobe -v error -protocol_whitelist file -print_format json -show_format -show_streams <path>`, timeout 30 s)
  - `pub async fn remux_faststart(src: &Path, dst: &Path) -> laravel::Result<()>` (`ffmpeg -nostdin -y -protocol_whitelist file -i <src> -map 0:v:0 -map 0:a:0? -c copy -map_metadata -1 -movflags +faststart <dst>`, timeout 60 s)
  - `pub async fn extract_poster(src: &Path, dst: &Path, at_ms: u64) -> laravel::Result<()>` (`ffmpeg -nostdin -y -protocol_whitelist file -ss <s.mmm> -i <src> -frames:v 1 -vf scale=-2:480 <dst>`, timeout 60 s)
  - `#[derive(Queueable)] pub struct ProcessVideo { pub video_id: u64 }` avec les options de job des Global Constraints.
  - Chemins absolus pour ffmpeg via `laravel::config().app.storage_path("app/videos/…")`.

Comportement de `handle` : vidéo introuvable ou `deleted_at` posé → `Ok(())` sans rien faire ; ffprobe → `from_ffprobe_json` → `check` ; refus ou JSON illisible → `status = failed`, `failure_reason = user_message()` (ou `"Ce fichier n'est pas une vidéo lisible."`), suppression de `upload`, `Ok(())` (pas de nouvelle tentative) ; succès → remux, poster, mise à jour `duration_ms/width/height/size_bytes` (taille de `video.mp4`), relecture de `deleted_at` (si posé entre-temps : supprimer les fichiers produits et s'arrêter), `status = ready`, suppression de `upload`. Erreur d'exécution d'ffmpeg (timeout, code ≠ 0) → l'erreur remonte (nouvelle tentative) ; `failed()` du job pose `status = failed` avec `"La préparation de la vidéo a échoué. Réessaie plus tard."`.

- [ ] **Step 1: Tests qui échouent** (`tests/process_video.rs`, `storage::fake("videos")`, `process::fake` qui renvoie le JSON des fixtures de la tâche 1 et crée les fichiers de sortie attendus) :
  - `a_valid_h264_video_becomes_ready` : `status == Ready`, dimensions et durée enregistrées, `video.mp4` et `poster.jpg` existent, `upload` manquant.
  - `ffmpeg_is_called_with_faststart_and_no_metadata` : la commande enregistrée contient `+faststart`, `-map_metadata`, `-1`, `-protocol_whitelist`.
  - `a_hevc_video_fails_with_the_iphone_message` : `Failed`, `failure_reason` = texte exact, `upload` supprimé, ffmpeg jamais appelé.
  - `an_unreadable_file_fails_cleanly` (ffprobe renvoie `garbage.txt`).
  - `a_deleted_video_is_not_processed` : `deleted_at` posé avant → aucun processus lancé.
  - `an_ffmpeg_crash_is_retried` : ffmpeg sort avec code 1 → `handle` renvoie `Err`.
- [ ] **Step 2:** `cargo test --test process_video` → FAIL.
- [ ] **Step 3:** Implémenter `ffmpeg.rs` puis `process_video.rs`.
- [ ] **Step 4:** `cargo test` → tout PASS.
- [ ] **Step 5:** `docs/lecons/etape1-t03-traitement-ffmpeg.md`.

### Task 4: Envoi d'une vidéo

**Files:**
- Create: `src/http/handlers/videos.rs` (`create`, `store`), `src/http/requests/mod.rs`, `src/http/requests/store_video.rs`, `src/queries/mod.rs`, `src/queries/quota.rs`
- Modify: `src/http/mod.rs`, `src/http/handlers/mod.rs`, `src/routes/web.rs`, `src/lib.rs`
- Test: `tests/video_upload.rs`, fixture `tests/fixtures/tiny.mp4` (vraie petite vidéo H.264 de 1 s, < 50 Ko, générée une fois avec ffmpeg dans Docker si ffmpeg absent sur Windows : `docker run --rm -v ${PWD}/tests/fixtures:/out jrottenberg/ffmpeg:7-alpine -f lavfi -i testsrc=size=180x320:rate=15 -t 1 -c:v libx264 -pix_fmt yuv420p /out/tiny.mp4` — ou l'image du projet une fois la tâche 8 faite)

**Interfaces:**
- Consumes: `Video`, `VideoFactory`, `VideoPaths`, `VIDEOS_DISK`, `ProcessVideo`.
- Produces:
  - Routes (groupe `Authenticate`) : `GET /videos/create` → `videos::create` (page Inertia `videos/Create`) ; `POST /videos` → `videos::store` avec `.middleware(Throttle::per_hour(10).bucket("video-uploads"))`.
  - `#[laravel::input] pub struct StoreVideo { video: UploadedFile /* required, mimes("video/mp4","video/quicktime"), max_kilobytes(15360) */, caption: Option<String> /* max_length(300) */ }`
  - `pub async fn bytes_used(user_id: u64) -> laravel::Result<u64>` et `pub async fn uploads_last_24h(user_id: u64) -> laravel::Result<u64>` dans `queries::quota` (vidéos dont `status <> 'failed' AND purged_at IS NULL` pour les octets ; toutes les lignes des dernières 24 h pour le nombre).
  - `store` : contrôle du quota → 422 sur le champ `video` avec `"Tu as atteint ta limite de stockage (500 Mo)."` ou `"Tu as atteint la limite de 20 vidéos par jour."` ; crée la ligne (`size_bytes = file.size()`) ; copie le fichier temporaire vers `VideoPaths::upload` du disque `videos` ; `ProcessVideo { video_id }.dispatch()` dans la file `media` ; redirection vers `videos::show` (tâche 5 — en attendant, route `GET /videos/{video:public_id}` déclarée par cette tâche avec un handler minimal que la tâche 5 complète).

- [ ] **Step 1: Tests qui échouent** :
  - `guests_cannot_see_the_upload_form` → redirection `/login`.
  - `a_user_can_upload_a_video` : `attach("video", Attachment::from_path("tests/fixtures/tiny.mp4"))` + légende → redirection vers la page vidéo, ligne `processing`, fichier `upload` présent sur le faux disque, `ProcessVideo` poussé sur la file `media`.
  - `a_text_file_renamed_mp4_is_rejected` : `Attachment::from_data(b"hello", "clip.mp4")` → `assert_invalid(&["video"])`, aucune ligne, disque vide.
  - `a_file_over_15_mb_is_rejected` : contenu MP4 valide gonflé à 15 361 Ko (en-tête de `tiny.mp4` + zéros) → 422 ou 413, aucune ligne.
  - `a_caption_over_300_chars_is_rejected`.
  - `the_storage_quota_is_enforced` : vidéos existantes totalisant 524 000 000 octets → 422 avec le message de stockage.
  - `failed_videos_do_not_count_toward_storage` : mêmes octets en `failed` → envoi accepté.
  - `the_daily_limit_is_enforced` : 20 vidéos créées dans les 24 h → 422 avec le message journalier.
- [ ] **Step 2:** `cargo test --test video_upload` → FAIL.
- [ ] **Step 3:** Implémenter requête, quota, handlers, routes.
- [ ] **Step 4:** `cargo test` → tout PASS.
- [ ] **Step 5:** `docs/lecons/etape1-t04-envoi.md`.

### Task 5: Page vidéo, flux, aperçu et visibilité

**Files:**
- Create: `src/policies/mod.rs`, `src/policies/video_policy.rs`
- Modify: `src/http/handlers/videos.rs` (`show`, `stream`, `poster`), `src/routes/web.rs`, `src/lib.rs`
- Test: `tests/video_show.rs`

**Interfaces:**
- Consumes: `Video::is_publicly_visible`, `VideoPaths`, `VIDEOS_DISK`.
- Produces:
  - `VideoPolicy::view(user: Option<&User>, video: &Video) -> bool` : visible publiquement, ou auteur, ou `is_admin`.
  - Routes publiques : `GET /videos/{video:public_id}` (Inertia `videos/Show`, props `video` = `VideoResource`), `GET /videos/{video:public_id}/stream`, `GET /videos/{video:public_id}/poster`.
  - `pub struct VideoResource { public_id, caption, status, failure_reason (auteur seulement), duration_ms, width, height, author: { id, name }, stream_url, poster_url, created_at }` — sérialisée en JSON, réutilisée par le fil (tâche 6). Jamais l'e-mail.
  - `stream` : `video/mp4` ; `poster` : `image/jpeg` ; tous deux via `storage::disk(VIDEOS_DISK)?.response(path)` + `Cache-Control: public, max-age=3600` ; 404 si la policy refuse ou si `status != ready`.

- [ ] **Step 1: Tests qui échouent** :
  - `anyone_can_watch_a_ready_video` : invité → page 200, flux 200 `content-type: video/mp4`, `x-content-type-options: nosniff`, `cache-control: public, max-age=3600`.
  - `range_requests_return_partial_content` : `Range: bytes=0-99` → 206, corps de 100 octets ; `Range: bytes=999999999-` → 416.
  - `processing_hidden_and_deleted_videos_are_404_for_others` (trois cas × page et flux, utilisateur B).
  - `the_author_sees_their_processing_and_failed_video` : page 200 avec `status` et `failure_reason` ; flux 404 tant que pas prête.
  - `admins_can_see_hidden_videos`.
  - `the_page_never_exposes_the_author_email`.
- [ ] **Step 2:** `cargo test --test video_show` → FAIL.
- [ ] **Step 3:** Implémenter policy, resource, handlers, routes.
- [ ] **Step 4:** `cargo test` → tout PASS.
- [ ] **Step 5:** `docs/lecons/etape1-t05-diffusion-et-droits.md`.

### Task 6: Fil « Récents » paginé par curseur

**Files:**
- Create: `src/queries/feed.rs`, `src/http/handlers/feed.rs`
- Modify: `src/routes/web.rs` (`/` pointe vers `feed::index` au lieu de `welcome::show`), `src/http/handlers/mod.rs`, `src/queries/mod.rs`
- Test: `tests/feed.rs` ; adapter `tests/welcome.rs`

**Interfaces:**
- Consumes: `Video`, `VideoResource`.
- Produces:
  - `pub const FEED_PAGE_SIZE: usize = 10;`
  - `pub async fn recent(cursor: Option<String>) -> laravel::Result<CursorPaginator<Video>>` : vidéos visibles, `order_by(created_at desc, id desc)`, `cursor_paginate(FEED_PAGE_SIZE)` ; auteur préchargé (pas de requête N+1).
  - `GET /` → Inertia `Feed` avec props `{ videos: VideoResource[], next_cursor: string | null }` ; `GET /feed?cursor=` → JSON de même forme.

- [ ] **Step 1: Tests qui échouent** :
  - `the_feed_shows_only_visible_videos_newest_first`.
  - `the_feed_is_paginated_by_ten` : 25 vidéos → 10 / 10 / 5, `next_cursor` nul à la fin.
  - `new_videos_do_not_cause_duplicates_or_gaps` : lire la page 1, créer 3 vidéos plus récentes, lire la page 2 avec le curseur → aucun `public_id` commun avec la page 1 et l'union couvre les 20 plus anciennes attendues.
  - `two_videos_with_the_same_timestamp_are_both_listed` (départage par `id`).
  - `an_invalid_cursor_returns_the_first_page_or_400` (pas de 500).
- [ ] **Step 2:** `cargo test --test feed` → FAIL.
- [ ] **Step 3:** Implémenter.
- [ ] **Step 4:** `cargo test` → tout PASS.
- [ ] **Step 5:** `docs/lecons/etape1-t06-fil-et-curseur.md`.

### Task 7: Interface React (fil vertical, lecteur, envoi, page vidéo)

**Files:**
- Create: `resources/js/hooks/useInView.ts`, `resources/js/hooks/useCursorFeed.ts`, `resources/js/components/VideoPlayer.tsx`, `resources/js/components/VideoFeed.tsx`, `resources/js/components/VideoCard.tsx`, `resources/js/components/UploadForm.tsx`, `resources/js/components/AppHeader.tsx`, `resources/js/types/video.ts`, `resources/js/pages/Feed.tsx`, `resources/js/pages/videos/Show.tsx`, `resources/js/pages/videos/Create.tsx`
- Modify: `resources/js/pages/Dashboard.tsx` (lien « Publier une vidéo » et vers le fil)

**Interfaces:**
- Consumes: props JSON des tâches 5 et 6 (`VideoResource`, `next_cursor`).
- Produces:
  - `useInView(ref, { threshold: 0.6 }) -> boolean`
  - `useCursorFeed(initial: VideoResource[], initialCursor: string | null, endpoint: string) -> { videos, loadMore(), hasMore, loading }` — un seul appel à la fois, ignore les doublons de `public_id`.
  - `<VideoPlayer video autoPlay muted onToggleMute />` : `playsInline`, `preload` = `"auto"` si active ou suivante, sinon `"metadata"` ; `poster={video.poster_url}` ; lecture si visible, pause sinon.
  - `<VideoFeed videos loadMore hasMore />` : `scroll-snap-type: y mandatory`, une vidéo par écran, monte un `<video>` seulement pour l'active et ses voisines, appelle `loadMore` à 3 vidéos de la fin.
  - `<UploadForm />` : champ fichier `accept="video/mp4,video/quicktime"`, refus côté client au-delà de 15 Mo (message, sans envoi), légende avec compteur 300, barre de progression (`useForm` d'Inertia), affichage des erreurs du serveur.
  - `videos/Show` : balises `<Head>` `og:title` (légende ou « Vidéo de {name} »), `og:image` (`poster_url` absolue), `og:type=video.other` (OpenGraph basique, spec 5.4) ; statut « En préparation… » (rafraîchissement auto toutes les 3 s tant que `processing`), message d'échec, ou lecteur.

- [ ] **Step 1:** Écrire `resources/js/types/video.ts` d'après `VideoResource`, puis les hooks et composants.
- [ ] **Step 2:** `npm run types:check` → 0 erreur ; `npm run check` → 0 erreur.
- [ ] **Step 3:** `npm run build` → réussit.
- [ ] **Step 4:** `docs/lecons/etape1-t07-interface-react.md` (chaque ligne des hooks et du lecteur ; les classes Tailwind par groupe).

Pas de test automatisé front dans cette étape (le projet n'a pas de testeur JS) : la vérification navigateur se fait en tâche 8.

### Task 8: Docker, file `media`, vérification de bout en bout

**Files:**
- Modify: `Dockerfile` (étape finale : `ffmpeg` dans `apt-get install` ; `mkdir -p /app/storage/app/videos` avant `chown`), `docker-compose.prod.yml` (volume `media:` monté sur `/app/storage/app/videos` pour `app`, `worker`, `media-worker` ; `worker` → `['./mon-app','queue:work','--queue=default']` ; nouveau service `media-worker` → `['./mon-app','queue:work','--queue=media','--concurrency=1']`, mêmes `depends_on` et `healthcheck: disable: true` que `worker`), `README.md` (section sauvegarde : `pg_dump` + archive du volume `media` ; commande d'espace disque), `package.json` (`dev:queue` → `queue:work --queue=default,media`)

- [ ] **Step 1:** `docker compose -f docker-compose.prod.yml config --quiet` → OK.
- [ ] **Step 2:** `docker compose -f docker-compose.prod.yml up -d --build --wait` → app et postgres `healthy`, worker, media-worker, scheduler `Up`. (Prévenir le contrôleur : build release long et gourmand en RAM.)
- [ ] **Step 3:** `docker compose -f docker-compose.prod.yml exec app ffprobe -version` → affiche une version ; `exec app id -u` → `10001` ; `exec app touch /app/storage/app/videos/.w` → succès.
- [ ] **Step 4:** Générer dans le conteneur une vidéo H.264 portrait 3 s et une vidéo HEVC 3 s (`ffmpeg -f lavfi -i testsrc=size=720x1280:rate=30 -t 3 -c:v libx264 …` et `-c:v libx265`), les copier sur l'hôte (`docker compose cp`), puis le contrôleur vérifie dans le navigateur (compte de test local) : envoi H.264 → « En préparation… » → lecture ; envoi HEVC → message iPhone exact ; le fil `/` affiche la vidéo ; logs du `media-worker` montrent le traitement.
- [ ] **Step 5:** Persistance : `down` puis `up -d --wait` → la vidéo est toujours lue.
- [ ] **Step 6:** `cargo test` → tout PASS.
- [ ] **Step 7:** `docs/lecons/etape1-t08-docker-et-file-media.md`.
