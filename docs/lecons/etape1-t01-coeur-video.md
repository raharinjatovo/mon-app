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
- L2 `use thiserror::Error;` : macro qui génère l'affichage des erreurs (voir L14-22).
- L4 : commentaire de doc (`///`) attaché à l'élément suivant.
- L5 `#[derive(Debug, Clone, PartialEq, Eq)]` : demande au compilateur d'écrire automatiquement : affichage de debug (`{:?}`, utile dans les tests qui échouent), copie (`Clone`), comparaison avec `==` (`PartialEq`, `Eq`).
- L6-12 `pub struct ProbeReport` : **struct** publique, 5 champs publics. `u64` = entier non signé 64 bits (millisecondes), `u32` = 32 bits (pixels), `Vec<String>` = liste de textes (les noms de codecs). La struct **possède** ses `String`.
- L14 : même `derive` pour l'erreur, plus `Error` (de thiserror).
- L15-24 `pub enum ProbeError` : une **enum** = « une valeur parmi plusieurs ». Les quatre cas : JSON illisible, durée absente, aucune piste vidéo, dimensions absentes (L22-23). Chaque `#[error("...")]` (L16, 18, 20, 22) est le texte d'affichage (`Display`) du cas qui suit.
- L26-31 `struct RawProbe` : copie **privée** (pas de `pub`) de la forme du JSON de ffprobe. `#[derive(Deserialize)]` la rend lisible par serde. `#[serde(default)]` (L26) : si `streams` manque, on prend une liste vide. `Option<RawFormat>` (L28) : `format` peut être absent → `None`.
- L33-39 `struct RawStream` : une piste. Tout est `Option` car une piste audio n'a pas de `width`/`height`. serde ignore les champs JSON non listés.
- L41-44 `struct RawFormat` : seule la `duration` nous intéresse. C'est un **texte** dans ffprobe (`"12.500000"`), d'où `Option<String>`.
- L46 `impl ProbeReport { ... }` : bloc de méthodes de la struct.
- L47-48 : doc. L47 `pub fn from_ffprobe_json(json: &str) -> Result<ProbeReport, ProbeError>` : prend un `&str` (**emprunt** en lecture seule du texte, on ne le consomme pas) et renvoie soit `Ok(ProbeReport)`, soit `Err(ProbeError)`. *(Notion : Result, `&`.)*
- L50 : `serde_json::from_str(json)` tente la lecture. `.map_err(|_| ProbeError::InvalidJson)` transforme n'importe quelle erreur serde en notre erreur. `?` à la fin : si c'est `Err`, la fonction s'arrête et renvoie l'erreur ; sinon on récupère la valeur. `|_| ...` est une **closure** (petite fonction anonyme) qui ignore son argument (`_`).
- L52-57 : chaîne d'`Option` : `raw.format` → `.and_then(|format| format.duration)` (prend la durée s'il y a un format) → `.and_then(... .parse().ok())` (convertit le texte en nombre `f64` ; `.ok()` transforme `Result` en `Option`) → `.filter(...)` (refuse NaN, infini, négatif) → `.ok_or(ProbeError::MissingDuration)?` (si `None`, devient l'erreur, et `?` sort). `raw.format` est **déplacé** (ownership) dans la chaîne : on ne s'en resservira pas.
- L58 : secondes → millisecondes : `* 1000.0`, `.round()` (arrondi), `as u64` (conversion de type explicite).
- L60-62 : trois variables **`mut`** (modifiables) : deux listes vides et `dimensions`, un `Option` vide (`None`). Rust déduit les types plus loin.
- L64 `for stream in raw.streams` : parcourt les pistes en les **consommant** (ownership : chaque `stream` nous appartient, on peut donc déplacer ses `String`).
- L65 : `unwrap_or_else(...)` : prend le nom du codec, sinon `"unknown"`.
- L66 `match stream.codec_type.as_deref()` : `as_deref` convertit `Option<String>` en `Option<&str>` pour comparer à des littéraux. Un `match` doit couvrir tous les cas.
- L67-72 : piste vidéo. On mémorise les dimensions de la **première** seulement (`if dimensions.is_none()`), on garde les `Option` telles quelles (une dimension absente reste `None`, voir L79), puis on ajoute le codec avec `push`.
- L73 : piste audio → on ajoute le codec. L74 `_ => {}` : tout le reste (sous-titres, données) est ignoré.
- L78 `dimensions.ok_or(ProbeError::NoVideoStream)?` : pas de piste vidéo → erreur. Le motif `let (width, height) = ...` **décompose** le tuple. Ici `width` et `height` sont encore des `Option<u32>`.
- L79-81 `let (Some(width), Some(height)) = (width, height) else { return Err(...) };` : **`let ... else`** : si l'un des deux est `None`, on sort avec `ProbeError::MissingDimensions` ; sinon `width` et `height` redeviennent de simples `u32` (c'est le *shadowing* : même nom, nouvelle variable). Avant ce correctif, une dimension absente devenait `0` et la règle de taille était contournée : un contrôle de validation doit **refuser en cas de doute**.
- L82-84 : une dimension égale à `0` est traitée comme absente (même erreur).
- L86-92 : construit et renvoie `Ok(ProbeReport { ... })`. Les champs écrits sans `:` (ex. `width,`) utilisent la variable du même nom. Pas de `;` final : la dernière expression est la valeur de retour.

## `src/media/rules.rs` : les règles (numéros de ligne propres à ce fichier)

- L1 `use super::probe::ProbeReport;` : `super` = le module parent (`media`).
- L3-4 : `pub const` : constantes publiques (90 000 ms, 1920 px). `90_000` : les `_` aident la lecture.
- L7-14 `pub enum Rejection` : les raisons de refus. Certains cas **portent des données** : `UnsupportedVideoCodec(String)` (le codec fautif), `TooLong { duration_ms }` (champs nommés), etc.
- L16 `impl Rejection` ; L18 `pub fn user_message(&self) -> String` : `&self` = on **emprunte** la valeur sans la consommer. Renvoie un `String` possédé.
- L19 `match self` : un bras par cas. L20 `UnsupportedVideoCodec(codec) if is_hevc(codec)` : le **garde** `if` ne retient ce bras que pour HEVC ; le message iPhone est le texte exact exigé. Le bras suivant (codec non HEVC) est le message générique. `.to_string()` transforme un `&str` littéral en `String`.
- Pour `TooLong`, `{ .. }` signifie « peu importe les champs ». `format!` assemble un texte avec `{}` ou `{MAX_SIDE_PX}` (variable insérée directement).
- L42-44 `fn is_hevc(codec: &str) -> bool` : privée (pas de `pub`). `matches!` teste `"hevc"` ou `"h265"`.
- L47 `pub fn check(report: &ProbeReport) -> Result<(), Rejection>` : emprunte le rapport ; `Ok(())` = succès sans valeur (`()` = « rien »).
- L48-50 : plus d'une piste vidéo ou audio → `TooManyStreams`. `return Err(...)` sort immédiatement.
- L51-53 : `.iter().find(...)` cherche un codec différent de `"h264"` ; `if let Some(codec) = ...` entre dans le bloc s'il en existe un. `codec.clone()` copie le `String` car on n'a qu'une référence (on ne peut pas la déplacer). L54-56 : pareil pour l'audio (`"aac"`).
- L57-61 : durée > 90 s. L62-67 : un côté > 1920 px (`||` = ou). La durée de exactement 90 s passe car la comparaison est `>` strict.
- L68 `Ok(())` : tout va bien. L'**ordre** des tests de règles compte : la première règle violée est celle renvoyée.
- L72-74 `poster_time_ms` : `1000.min(duration_ms / 2)` = le plus petit de 1000 et de la moitié (division entière).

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
- `poster_time_is_one_second_or_half` : 12 500 → 1000 ; 800 → 400 ; 0 → 0.

## Fixtures `tests/fixtures/ffprobe/`
Des fichiers qui imitent la vraie sortie de `ffprobe -v error -print_format json -show_format -show_streams` : `streams[]` et `format.duration` (texte). `garbage.txt` n'est volontairement pas du JSON.

## À retenir
- Une enum + `match` oblige à traiter chaque cas, ce qui évite d'oublier un refus.
- `Result` + `?` : l'échec fait partie du type de retour, pas d'exception cachée.
- `&` emprunte : `check` lit le rapport sans en prendre possession.
- Le TDD : les tests ont d'abord échoué (module `media` introuvable), puis le code les a fait passer.
