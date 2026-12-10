# Leçon étape 1 – tâche 3 : enveloppes ffmpeg et job `ProcessVideo`

Objectif : après un envoi, un **job** (une tâche exécutée en arrière-plan par la file `media`) vérifie la vidéo avec `ffprobe`, la prépare avec `ffmpeg` **sans la ré-encoder**, produit une affiche (`poster.jpg`) et passe la vidéo à `ready`, ou à `failed` avec une raison lisible.

Rappels de la leçon 1 : **struct**, **enum**, **`Option<T>`**, **`Result` / `?`**, **async/await**, **ownership / `&`** (propriété et emprunt), **modules** (`mod`, `pub`, `use`). Nouveauté : **`Drop`**, le code qui s'exécute automatiquement quand une valeur disparaît.

## L'idée générale (à lire d'abord)
- ffmpeg est un **programme externe** : il ne sait lire que de vrais fichiers sur le disque de la machine. Notre disque `videos` peut être local, ou S3 demain. On n'ouvre donc jamais ffmpeg sur un chemin du disque `videos`.
- Le job fait donc : **1.** copier `upload` du disque `videos` dans un dossier temporaire ; **2.** lancer ffprobe / ffmpeg sur ces fichiers temporaires ; **3.** recopier `video.mp4` et `poster.jpg` vers le disque `videos` avec l'API de stockage ; **4.** supprimer `upload`. Le dossier temporaire est supprimé à la fin, quoi qu'il arrive.
- Les copies se font **par morceaux** (flux) : une vidéo de 15 Mo n'est jamais chargée en entier en mémoire (`get` refuse d'ailleurs plus de 8 Mio).

## `src/media/mod.rs`
- L1-2 `//!` : documentation du module, mise à jour (on y ajoute « enveloppes ffmpeg »).
- L4 `pub mod ffmpeg;` : nouvelle ligne. Elle dit à Rust de charger `src/media/ffmpeg.rs`. Sans elle, le fichier serait ignoré. *(modules)*
- L5-7 : les trois modules existants (`paths`, `probe`, `rules`).

## `src/media/ffmpeg.rs` : lancer les programmes
- L1-6 `//!` : explique le rôle du fichier. `-protocol_whitelist file` interdit à ffmpeg d'ouvrir autre chose qu'un fichier local : un fichier malveillant ne peut pas lui faire télécharger une URL.
- L8 `use std::ffi::OsString;` : un `OsString` est un texte « du système d'exploitation » (un chemin Windows n'est pas toujours de l'UTF-8). Les arguments d'un processus sont de ce type.
- L9 `use std::path::Path;` : le type d'un **chemin emprunté** (comme `&str` pour un texte). *(ownership / `&`)*
- L11 `use laravel::prelude::*;` : importe les outils courants du framework, dont `30.seconds()` (écrire une durée avec un nombre).
- L12 `use laravel::process::Process;` : le constructeur de commande du framework.
- L14-18 : documentation de `probe`. Un code de sortie non nul de ffprobe signifie « fichier illisible » : ce n'est pas une panne, c'est une réponse.
- L19 `pub async fn probe(path: &Path) -> laravel::Result<String>` : fonction **asynchrone** (elle attend la fin du processus). Elle **emprunte** le chemin (`&Path`, on ne le consomme pas) et renvoie un `Result` : soit le JSON (`String`), soit une erreur.
- L20-33 `Process::new(command(&[...], &[path]))` : construit la commande. Chaque argument est un élément distinct : **pas de shell**, donc aucune injection possible, même si un nom de fichier contenait des espaces ou des `;`.
- L21-31 : les options de ffprobe : `-v error` (peu de bruit), `-protocol_whitelist file`, sortie `json`, avec le format et les flux.
- L32 `&[path]` : le chemin, ajouté en dernier.
- L34 `.timeout(30.seconds())` : si ffprobe dépasse 30 s, il est arrêté et on obtient une erreur.
- L35-36 `.run().await?` : lance et attend. Le **`?`** renvoie l'erreur à l'appelant (programme introuvable, délai dépassé) ; sinon on garde le résultat. Contrairement aux fonctions suivantes, on **n'appelle pas** `ensure_successful()` : un code ≠ 0 n'est pas une erreur ici.
- L38 `Ok(result.output().into_owned())` : renvoie la sortie standard (le JSON) en `String` possédée (`Ok(...)` = « tout va bien, voici la valeur »).
- L41-42 : documentation : `-c copy` copie les pistes sans ré-encoder, `+faststart` met l'index au début du fichier pour que la lecture commence avant la fin du téléchargement.
- L43 `pub async fn remux_faststart(src: &Path, dst: &Path) -> laravel::Result<()>` : deux chemins empruntés ; renvoie `Result<()>` : `Ok(())` = « fait, rien à rendre ».
- L44-47 `let mut args = command(...)` : début de la liste d'arguments. `mut` car on va ajouter des éléments. Les options `-nostdin` (ne jamais attendre le clavier), `-y` (écraser la sortie), `-i` + la source.
- L48-62 `args.extend(...)` : ajoute la suite : `-map 0:v:0` (première piste vidéo), `-map 0:a:0?` (première piste audio, **si elle existe** : le `?` la rend facultative), `-c copy`, `-map_metadata -1` (efface les métadonnées : lieu GPS, appareil…), `-movflags +faststart`. `.map(OsString::from)` convertit chaque texte en `OsString`.
- L63 `args.push(dst.into());` : le fichier de sortie, en dernier.
- L65-69 : lance avec un délai de 60 s ; cette fois `.ensure_successful()?` transforme un code de sortie ≠ 0 en **erreur** : l'erreur remonte, le job sera retenté.
- L71 `Ok(())` : succès.
- L74-75 `extract_poster(src, dst, at_ms: u64)` : `u64` = entier positif 64 bits (millisecondes).
- L76 `format!("{}.{:03}", at_ms / 1000, at_ms % 1000)` : fabrique « secondes.millisecondes », par exemple 1000 donne `1.000`, 400 donne `0.400`. `/` = division entière, `%` = reste, `{:03}` = 3 chiffres complétés par des zéros.
- L78-90 : début de commande : `-ss <instant>` placé **avant** `-i` (saut rapide), puis la source.
- L91 : `-frames:v 1` (une seule image), `-vf scale=-2:480` (480 px de haut, largeur proportionnelle et paire).
- L92 : le fichier de sortie. L94-100 : exécution, délai 60 s, erreur si code ≠ 0.
- L103-108 `fn command(texts: &[&str], paths: &[&Path]) -> Vec<OsString>` : petite fonction **privée** (sans `pub`, invisible hors du fichier) qui assemble la liste. `&[&str]` = emprunt d'une suite de textes empruntés. L105 `texts.iter().map(OsString::from).collect()` convertit chaque texte et rassemble en `Vec` (liste). L106 ajoute les chemins. L107 renvoie la liste.

## `src/jobs/mod.rs`
- `mod process_video;` : charge le fichier du job (privé : seul le dossier `jobs` le voit).
- `pub use process_video::{ProcessVideo, mark_failed};` : **ré-exporte** les deux noms publics pour qu'on écrive `app::jobs::ProcessVideo`. *(modules)*

## `src/jobs/process_video.rs`
### Imports et constantes
- L1 `use std::path::{Path, PathBuf};` : `Path` = chemin emprunté, `PathBuf` = chemin **possédé** (comme `&str` / `String`).
- L3 `update!` : macro du framework pour modifier une ligne de la base. L4 : `Queueable` et `job`, pour déclarer un job. L5 : le disque (`Disk`), `Bytes` (des octets) et le module `storage`. L6 : `Uuid`. L7 : outils de **flux** (`Stream`, `try_next`, `try_stream!`). L8 : lecture / écriture asynchrones de fichiers (`tokio`).
- L10-13 : nos propres modules (`crate::` = racine de notre bibliothèque).
- L15-16 : deux messages fixes, des constantes `&str`.

### Le dossier temporaire et `Drop`
- L24 `struct ScratchDir(PathBuf);` : une **struct à un seul champ sans nom** (« tuple struct ») qui contient le chemin du dossier.
- L26-37 `impl ScratchDir` : méthodes.
- L27 `fn create(public_id: &Uuid) -> std::io::Result<Self>` : crée le dossier. `Self` = `ScratchDir`. `io::Result` = résultat d'une opération sur les fichiers.
- L28 : `temp_dir()/mon-app-media/<public_id>`. `.join(...)` ajoute un morceau de chemin. Le nom ne vient que du `public_id`, jamais du client.
- L29 `let _ = std::fs::remove_dir_all(&path);` : supprime un reste éventuel d'une tentative précédente. `let _ =` ignore volontairement le résultat (le dossier n'existe en général pas).
- L30 `create_dir_all(&path)?;` : le crée ; **`?`** propage l'erreur.
- L31 `Ok(Self(path))` : renvoie la struct ; `path` est **déplacé** dedans (ownership).
- L34-36 `fn file(&self, name: &str) -> PathBuf` : donne le chemin d'un fichier du dossier ; `&self` = on emprunte la struct sans la consommer.
- L39-43 `impl Drop for ScratchDir` : **`Drop`** est un trait spécial : sa méthode `drop` est appelée **automatiquement** quand la valeur sort de portée. Ici elle supprime le dossier. Comme `scratch` vit jusqu'à la fin de `handle`, le nettoyage a lieu sur **tous** les chemins : succès, refus, erreur remontée par un `?`, ou annulation par le délai du job. Pas de risque d'oublier un `remove` dans une branche.

### Copier entre disque et fichiers locaux
- L46 `async fn download(disk: &Disk, path: &str, destination: &Path) -> laravel::Result<()>` : emprunte le disque, un chemin sur le disque et un chemin local.
- L47 `disk.read_stream(path).await?` : ouvre le fichier en lecture par flux. L48 crée le fichier local.
- L50-52 `while let Some(chunk) = file.stream.try_next().await? { ... }` : boucle tant que le flux fournit un morceau (`Some`). Chaque `chunk` est écrit (`write_all`). `Option` : `None` = fin du flux. *(Option)*
- L53 `flush()` : vide les tampons pour que tout soit écrit.
- L59-63 `upload` : ouvre le fichier local (L60) et envoie au disque un flux de morceaux (L62).
- L66 `fn chunks_of(mut file: tokio::fs::File) -> impl Stream<Item = std::io::Result<Bytes>> + Send + 'static` : renvoie « quelque chose qui est un flux de morceaux d'octets ». `impl Stream` cache le type exact ; `Send + 'static` exigés par le disque (le flux peut changer de fil d'exécution et ne doit emprunter rien de local). Le fichier est **possédé** par le flux (`file` passé par valeur).
- L67-76 `try_stream! { ... }` : on écrit une boucle et chaque `yield` produit un morceau. L68 : un tampon de 64 Kio. L70 : lit jusqu'à 64 Kio. L71-73 : 0 octet lu = fin du fichier, on sort. L74 : `yield` envoie les octets lus (copie de la partie utile `&buffer[..read]`). Le `?` de L70 place l'erreur dans le flux.

### `mark_failed`
- L81 `pub async fn mark_failed(video_id: u64, reason: &str) -> laravel::Result<()>` : publique, car le hook `failed()` et les tests s'en servent.
- L82-84 `let Some(mut video) = ... else { return Ok(()); };` : « si la vidéo existe, je la nomme `video`, sinon je m'arrête avec `Ok(())` ». `find` renvoie `Option` : `None` = introuvable. *(Option)* `as i64` convertit l'identifiant du job (`u64`) au type de la colonne (`i64`).
- L85-87 : si la vidéo n'est plus `Processing` (déjà prête, par exemple), on ne touche à rien. `!=` compare deux variantes de l'**enum** `VideoStatus`.
- L89 : calcule le chemin de l'envoi brut avant de modifier la vidéo.
- L90-94 `update!(video { ... }).await?` : écrit `status = Failed` et la raison (`Some(...)` : colonne facultative remplie).
- L95 : supprime `upload` du disque : le quota de l'utilisateur est libéré.

### Le job
- L100-103 `#[derive(Queueable)] pub struct ProcessVideo { pub video_id: u64 }` : le job ne transporte que l'identifiant ; le modèle est relu au moment de l'exécution (il a pu changer entre-temps).
- L105 `#[job(tries = 3, backoff = [10.seconds(), 1.minutes()], timeout = 2.minutes(), queue = "media")]` : 3 tentatives, attente de 10 s puis 1 min entre elles, 2 min maximum par tentative, file `media`.
- L107 `pub async fn handle(self)` : appelée par le worker. `self` : le job est consommé.
- L108-110 : vidéo introuvable : `Ok(())`, rien à faire. L111-113 : vidéo supprimée (`deleted_at` rempli) : on s'arrête sans rien lancer.
- L115-117 : le disque, les chemins, le dossier temporaire (`?` : erreur si la création échoue).
- L118-122 : trois chemins locaux (l'envoi, la sortie, l'affiche), regroupés en un **tuple** `(a, b, c)` déstructuré dans trois variables.
- L124 : copie `upload` vers le dossier temporaire.
- L126-134 : analyse. L127 lance ffprobe. L128 transforme le JSON en rapport (`from_ffprobe_json`) ; `map_err` remplace l'erreur par le message « pas une vidéo lisible » ; `and_then` enchaîne avec `rules::check`, dont le refus devient un texte lisible (`user_message()`). Résultat : `verdict` est `Ok(rapport)` ou `Err(texte)`. *(Result)*
- L135-138 `match verdict`: sur `Err(reason)`, on marque la vidéo `failed` et **on termine avec `Ok(())`** (`return ...`) : un refus est définitif, inutile de réessayer.
- L141-142 : remux puis affiche (à l'instant `poster_time_ms`). Un `?` : si ffmpeg plante ou dépasse 60 s, l'erreur remonte et le worker retentera.
- L143-144 : envoie les deux fichiers au disque. L145 : taille de `video.mp4` mesurée sur le disque.
- L148-153 : **relecture** de la vidéo. `current.filter(|video| video.deleted_at.is_none())` garde la vidéo seulement si elle n'est pas supprimée. Sinon (`else`), on efface les fichiers produits et on s'arrête : un utilisateur a pu supprimer sa vidéo pendant le traitement.
- L155-163 : met à jour durée, dimensions et taille, remet `failure_reason` à `None`, puis passe `status` à `Ready`. `as i32` convertit un entier vers le type de la colonne.
- L164 : supprime `upload`. L166 : `Ok(())`.
- L169-173 `async fn failed(self, error: &laravel::Error)` : hook appelé quand le job a définitivement échoué (3 tentatives épuisées). L170 consigne l'erreur dans les logs ; L172 marque la vidéo `failed` avec « La préparation de la vidéo a échoué. Réessaie plus tard. ».

## `tests/process_video.rs` : les tests
Principe : pas de vrai ffmpeg dans `cargo test`. `process::fake()` remplace les processus ; `storage::fake("videos")` remplace le disque par un dossier temporaire isolé.
- L1-6 : imports. L8-10 : les fixtures ffprobe de la tâche 1 lues à la compilation (`include_str!`), servant de « fausse sortie » ffprobe. L12-14 : les messages attendus, textuels.
- L18-25 `fake_ffmpeg_output` : **le faux ffmpeg ne crée aucun fichier**. Le framework accepte une fonction pour répondre à une commande : on y écrit nous-mêmes le dernier argument (le fichier de sortie), comme ferait ffmpeg. Le job trouve ainsi de vrais fichiers à copier. `.expect("...")` = « panique avec ce message si `Err`/`None` » (acceptable dans un test).
- L27-32 `fake_processes` : `ffprobe *` renvoie le JSON donné, `ffmpeg *` appelle la fonction ci-dessus ; `*` remplace n'importe quel texte. `prevent_stray_processes()` fait échouer toute autre commande imprévue.
- L36-38 `runs_of` : compte les lancements d'un programme. Les assertions du framework comparent la ligne **entière** (sans jokers), d'où ce petit outil.
- L41-47 `processing_video` : crée une vidéo `Processing` (usine de la tâche 2) et dépose un faux `upload` sur le disque factice. Renvoie un tuple.
- L49-70 `a_valid_h264_video_becomes_ready` : le job termine `Ready` avec 1080×1920, 12 500 ms, la taille de `video.mp4` ; `video.mp4` et `poster.jpg` existent, `upload` a disparu.
- L72-93 `ffmpeg_is_called_with_faststart_and_no_metadata` : un lancement d'ffmpeg contient `+faststart`, `-map_metadata -1` et `-protocol_whitelist file` ; `windows(2)` regarde les arguments deux par deux. Il y a exactement 2 lancements ffmpeg et 1 ffprobe.
- L95-112 `a_hevc_video_fails_with_the_iphone_message` : `Failed`, message exact, `upload` supprimé, ffmpeg jamais lancé.
- L114-131 `an_unreadable_file_fails_cleanly` : ffprobe renvoie du texte non JSON : `Failed`, message « pas une vidéo lisible », `upload` supprimé.
- L133-151 `a_deleted_video_is_not_processed` : vidéo supprimée : `assert_nothing_ran` (aucun processus), statut resté `Processing`.
- L153-182 `an_ffmpeg_crash_is_retried` : ffmpeg sort avec le code 1. `handle` renvoie `Err` (donc nouvelle tentative), la vidéo reste `Processing`, `upload` est conservé pour la tentative suivante, et le **dossier temporaire a bien été supprimé** (`Drop`, L174-180).
- L184-197 `giving_up_marks_the_video_failed_and_frees_the_upload` : le framework ne permet pas de fabriquer à la main l'objet `Attempt` nécessaire pour appeler `failed()`. Le test appelle donc `mark_failed`, que `failed()` appelle : `Failed`, raison enregistrée, `upload` supprimé.

## À retenir
- **Ne jamais donner à un programme externe autre chose qu'un fichier local** : on copie, on traite, on rend.
- **`Drop`** garantit un nettoyage sur tous les chemins d'un programme, y compris les erreurs.
- **Erreur définitive ≠ erreur temporaire** : un refus de validation s'enregistre (`Ok(())`), une panne de ffmpeg remonte (`Err`) pour être retentée.
- **Flux** : on déplace de gros fichiers morceau par morceau, sans les charger en mémoire.
- **Un faux qui doit « produire » quelque chose** (ici un fichier) se programme avec une fonction, pas seulement avec un texte.
