# Leçon étape 1 – tâche 1 : le cœur « vidéo » pur

Objectif : écrire du code qui **décide** si une vidéo est acceptable, à partir du texte JSON produit par `ffprobe`. Rien ici ne lance ffmpeg, ne touche à HTTP ni à la base : ce sont des fonctions « pures » (mêmes entrées, mêmes sorties), donc faciles à tester.

Rappels de la leçon 1 : **struct** (regrouper des champs), **types** (`u32`, `String`, `Vec<T>`, `Option<T>`), **Result / `?`** (gérer l'échec sans exception), **ownership / `&`** (qui possède une valeur, qui l'emprunte), **modules** (`mod`, `pub`, `use`).

## `src/lib.rs`, ligne 8 : `pub mod media;`
Déclare le module `media` dans la bibliothèque `app`. Sans cette ligne, le dossier `src/media/` est ignoré par Rust. `pub` le rend visible depuis l'extérieur (les tests font `use app::media::...`). *(Notion : modules.)*

## `src/media/mod.rs`
- Lignes 1-2 : `//!` est un commentaire de documentation du module lui-même.
- Ligne 4 : `pub mod probe;` → Rust cherche `src/media/probe.rs`.
- Ligne 5 : `pub mod rules;` → idem pour `rules.rs`.

## `src/media/probe.rs` : lire le rapport ffprobe

- L1 `use serde::Deserialize;` : importe le trait qui permet de **construire une struct depuis du JSON**.
- L2 `use thiserror::Error;` : macro qui génère l'affichage des erreurs (voir L16-26).
- L4 : commentaire de doc (`///`) attaché à l'élément suivant.
- L5 `#[derive(Debug, Clone, PartialEq, Eq)]` : demande au compilateur d'écrire automatiquement : affichage de debug (`{:?}`, utile dans les tests qui échouent), copie (`Clone`), comparaison avec `==` (`PartialEq`, `Eq`).
- L6-14 `pub struct ProbeReport` : **struct** publique, 6 champs publics. `format_name` (L8) est le **conteneur** que ffprobe a reconnu (`mov,mp4,m4a,3gp,3g2,mj2` pour un MP4/MOV) ; `u64` = entier non signé 64 bits (millisecondes), `u32` = 32 bits (pixels), `Vec<String>` = liste de textes (les noms de codecs). La struct **possède** ses `String`.
- L16 : même `derive` pour l'erreur, plus `Error` (de thiserror).
- L17-26 `pub enum ProbeError` : une **enum** = « une valeur parmi plusieurs ». Les quatre cas : JSON illisible, durée absente, aucune piste vidéo, dimensions absentes (L24-25). Chaque `#[error("...")]` est le texte d'affichage (`Display`) du cas qui suit.
- L28-33 `struct RawProbe` : copie **privée** (pas de `pub`) de la forme du JSON de ffprobe. `#[derive(Deserialize)]` la rend lisible par serde. `#[serde(default)]` (L30) : si `streams` manque, on prend une liste vide. `Option<RawFormat>` (L32) : `format` peut être absent → `None`.
- L35-44 `struct RawStream` : une piste. Tout est `Option` car une piste audio n'a pas de `width`/`height`. serde ignore les champs JSON non listés. Deux champs servent à la **rotation** : `side_data_list` (L41-42, liste vide par défaut) et `tags` (L43).
- L46-54 `RawSideData` et `RawTags` : les deux endroits où ffprobe écrit la rotation. Les téléphones filment en portrait en enregistrant une image 1920×1080 **couchée** et une « matrice d'affichage » (`side_data_list[].rotation`, par exemple `-90`) qui dit au lecteur de la redresser. Les vieux fichiers utilisent l'étiquette `tags.rotate` (texte, par exemple `"90"`).
- L56-60 `struct RawFormat` : la `duration` (un **texte** dans ffprobe, `"12.500000"`, d'où `Option<String>`) et le `format_name`.
- L62 `impl RawStream` : méthodes de la piste brute. L65-77 `rotation()` : `find_map` prend la première rotation de la matrice d'affichage ; `or_else` essaie sinon `tags.rotate` (`.trim().parse().ok()` : texte → nombre, `None` si illisible) ; `filter` écarte NaN/infini ; `unwrap_or(0.0)` : pas de rotation = 0°.
- L80-83 `is_quarter_turn()` : arrondit, ramène l'angle dans 0-359 avec `rem_euclid(360)` (qui, contrairement à `%`, donne un résultat positif : -90 devient 270) et répond vrai pour 90 ou 270. Pour 0° et 180° la largeur reste la largeur.
- L86 `impl ProbeReport { ... }` : bloc de méthodes de la struct.
- L87-90 : doc. L91 `pub fn from_ffprobe_json(json: &str) -> Result<ProbeReport, ProbeError>` : prend un `&str` (**emprunt** en lecture seule du texte) et renvoie soit `Ok(ProbeReport)`, soit `Err(ProbeError)`. *(Notion : Result, `&`.)*
- L92 : `serde_json::from_str(json)` tente la lecture. `.map_err(|_| ProbeError::InvalidJson)` transforme n'importe quelle erreur serde en notre erreur. `?` : si c'est `Err`, la fonction s'arrête ; sinon on récupère la valeur. `|_| ...` est une **closure** qui ignore son argument.
- L94-98 : on sort `format` de `raw`, puis on lit `format_name` (`.as_ref()` pour **emprunter** sans consommer, `.unwrap_or_default()` : texte vide s'il manque). Un nom vide sera refusé par les règles.
- L99-103 : chaîne d'`Option` sur la durée : `.and_then(|format| format.duration)` → `.and_then(... .parse().ok())` (texte → `f64`) → `.filter(...)` (refuse NaN, infini, négatif) → `.ok_or(ProbeError::MissingDuration)?`.
- L104 : secondes → millisecondes : `* 1000.0`, `.round()`, `as u64`.
- L106-108 : trois variables **`mut`** : deux listes vides et `dimensions` (`None`).
- L110 `for stream in raw.streams` : parcourt les pistes en les **consommant**. L111 : on calcule `quarter_turn` **avant** de déplacer `codec_name` (sinon le compilateur refuse d'emprunter une piste déjà partiellement déplacée).
- L112 : `unwrap_or_else(...)` : nom du codec, sinon `"unknown"`. L113 `match stream.codec_type.as_deref()` : un `match` doit couvrir tous les cas.
- L114-123 : piste vidéo. On mémorise les dimensions de la **première** seulement ; si l'image est tournée d'un quart de tour, **largeur et hauteur sont échangées** (L116-120) : une vidéo 1920×1080 avec rotation -90° devient 1080×1920, ce que verra le spectateur. La règle des 1920 px porte sur le plus grand côté, donc l'échange ne la change pas ; il sert à enregistrer la bonne forme (portrait) pour l'affichage. Puis on ajoute le codec avec `push`.
- L124 : piste audio → on ajoute le codec. L125 `_ => {}` : le reste est ignoré.
- L129 `dimensions.ok_or(ProbeError::NoVideoStream)?` : pas de piste vidéo → erreur ; le motif `let (width, height) = ...` **décompose** le tuple (encore des `Option<u32>`).
- L130-132 `let (Some(width), Some(height)) = (width, height) else { return Err(...) };` : **`let ... else`** : si l'un des deux est `None`, on sort avec `MissingDimensions`. Un contrôle de validation doit **refuser en cas de doute**.
- L133-135 : une dimension égale à `0` est traitée comme absente.
- L137-144 : construit et renvoie `Ok(ProbeReport { ... })`, avec `format_name` en tête. Pas de `;` final : la dernière expression est la valeur de retour.

## `src/media/rules.rs` : les règles (numéros de ligne propres à ce fichier)

- L1 `use super::probe::ProbeReport;` : `super` = le module parent (`media`).
- L3-4 : `pub const` : constantes publiques (90 000 ms, 1920 px). `90_000` : les `_` aident la lecture.
- L8-15 `pub enum Rejection` : les raisons de refus. Certains cas **portent des données** : `UnsupportedContainer(String)` (le conteneur refusé, L9), `UnsupportedVideoCodec(String)`, `TooLong { duration_ms }` (champs nommés), etc.
- L17 `impl Rejection` ; L19 `pub fn user_message(&self) -> String` : `&self` = on **emprunte** la valeur sans la consommer.
- L20 `match self` : un bras par cas. L21-23 : conteneur refusé, message « Ce fichier n'est pas un MP4 ou un MOV… » (`_` : on n'a pas besoin du nom ici). L24 `UnsupportedVideoCodec(codec) if is_hevc(codec)` : le **garde** `if` ne retient ce bras que pour HEVC ; le message iPhone est le texte exact exigé. Le bras suivant est le message générique.
- Pour `TooLong`, `{ .. }` signifie « peu importe les champs ». `format!` assemble un texte avec `{}` ou `{MAX_SIDE_PX}`.
- L46-48 `fn is_hevc(codec: &str) -> bool` : privée. `matches!` teste `"hevc"` ou `"h265"`.
- L51 `pub fn check(report: &ProbeReport) -> Result<(), Rejection>` : emprunte le rapport ; `Ok(())` = succès sans valeur.
- L52-55 : **première règle, le conteneur**. `ffprobe` choisit lui-même le format d'après le *contenu* du fichier ; un fichier qui n'est pas un MP4 mais, par exemple, une playlist (`hls`) serait lu autrement. `starts_with("mov,mp4")` n'accepte que la famille MP4/MOV (`format_name` des deux est `mov,mp4,m4a,3gp,3g2,mj2`) ; un nom vide ou autre est refusé.
- L56-58 : plus d'une piste vidéo ou audio → `TooManyStreams`. `return Err(...)` sort immédiatement.
- L59-61 : `.iter().find(...)` cherche un codec différent de `"h264"` ; `if let Some(codec) = ...` entre dans le bloc s'il en existe un. `codec.clone()` copie le `String` car on n'a qu'une référence. L62-64 : pareil pour l'audio (`"aac"`).
- L65-69 : durée > 90 s. L70-75 : un côté > 1920 px (`||` = ou). Exactement 90 s passe car la comparaison est `>` strict.
- L76 `Ok(())` : tout va bien. L'**ordre** des tests de règles compte : la première règle violée est celle renvoyée.
- L79-82 `poster_time_ms` : `1000.min(duration_ms / 2)` = le plus petit de 1000 et de la moitié (division entière).

## `tests/media_core.rs` : les tests
Le fichier est dans `tests/`, donc il utilise la bibliothèque de l'extérieur (`use app::media::...`). Les fixtures JSON sont embarquées à la compilation par `include_str!` (constantes `&str`). `parse()` est un petit utilitaire : `expect(...)` plante le test avec un message si la fixture est illisible. `assert_eq!(a, b)` échoue si `a != b` (d'où `PartialEq` et `Debug` sur nos types).

- `parses_h264_portrait` : 1080×1920, 12 500 ms, codecs `h264` / `aac` lus correctement.
- `rejects_invalid_json` : un fichier texte donne `Err(InvalidJson)`.
- `accepts_h264_aac` : le cas normal passe (`Ok(())`).
- `accepts_h264_without_audio` : une vidéo muette est acceptée.
- `rejects_hevc_with_iphone_message` : refus `UnsupportedVideoCodec("hevc")` et message exact. `.unwrap_err()` extrait l'erreur (et plante si c'était `Ok`).
- `rejects_opus_audio` : audio autre qu'AAC refusé.
- `rejects_two_video_streams` : deux pistes vidéo → `TooManyStreams`.
- `rejects_91_seconds` : 91 s → `TooLong { duration_ms: 91_000 }`.
- `accepts_exactly_90_seconds` : la limite elle-même est acceptée (`let mut` : on modifie le rapport lu).
- `rejects_side_over_1920` : 2160×3840 → `TooLarge`.
- `rejects_missing_dimensions` : une piste vidéo sans `width`/`height` → `Err(MissingDimensions)` (fixture `no_dimensions.json`) ; on ne laisse pas passer un fichier aux dimensions inconnues.
- `rejects_missing_duration` : pas de `format.duration` → `Err(MissingDuration)` (`no_duration.json`).
- `rejects_audio_only_file` : seulement de l'audio → `Err(NoVideoStream)` (`audio_only.json`).
- `reads_the_container_format_name` : `format_name` vaut `mov,mp4,m4a,3gp,3g2,mj2` pour la fixture normale.
- `rejects_a_container_that_is_not_mp4_or_mov` : la fixture `hls_playlist.json` (conteneur `hls`) donne `UnsupportedContainer("hls")` et le message français exact.
- `rejects_an_empty_container_name` : un nom de conteneur vide est refusé aussi.
- `a_minus_90_display_matrix_swaps_width_and_height`, `a_plus_90_display_matrix_swaps_width_and_height` : image 1920×1080 + rotation ∓90° dans `side_data_list` → 1080×1920.
- `the_rotate_tag_swaps_width_and_height` : même résultat avec l'ancienne étiquette `tags.rotate` (90 et 270).
- `a_180_or_zero_rotation_keeps_the_dimensions` : 180° et 0° ne changent rien (1920×1080).
- `a_rotated_video_is_still_checked_against_the_side_limit` : 3840×2160 tournée → 2160×3840, toujours refusée (`TooLarge`).
- `poster_time_is_one_second_or_half` : 12 500 → 1000 ; 800 → 400 ; 0 → 0.

## Fixtures `tests/fixtures/ffprobe/`
Des fichiers qui imitent la vraie sortie de `ffprobe -v error -print_format json -show_format -show_streams` : `streams[]` et `format.duration` (texte). `garbage.txt` n'est volontairement pas du JSON. `hls_playlist.json` a `format_name: "hls"` ; les fichiers `rotated_*.json` ont une image 1920×1080 (ou 3840×2160) avec une rotation de 0°, ±90°, 180° ou 270°, soit dans `side_data_list`, soit dans `tags.rotate`.

## À retenir
- Une enum + `match` oblige à traiter chaque cas, ce qui évite d'oublier un refus.
- `Result` + `?` : l'échec fait partie du type de retour, pas d'exception cachée.
- `&` emprunte : `check` lit le rapport sans en prendre possession.
- Le TDD : les tests ont d'abord échoué (module `media` introuvable), puis le code les a fait passer.
