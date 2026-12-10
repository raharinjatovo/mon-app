# Leçon étape 1 – tâche 2 : schéma, modèle `Video`, disque et chemins

Objectif : donner à l'application une **table `videos`**, un **modèle Rust `Video`** qui la représente, un **disque de stockage `videos`**, et **un seul module** qui connaît l'emplacement des fichiers.

Rappels de la leçon 1 : **struct**, **types** (`i64`, `u64`, `String`, `bool`), **`Option<T>`** (une valeur ou rien), **`Result` / `?`**, **async/await**, **ownership / `&`** (propriété et emprunt), **modules** (`mod`, `pub`, `use`).

## `database/migrations/2026_12_09_000001_add_is_admin_to_users_table.rs`
Une **migration** = un script Rust qui modifie la base. Le nom commence par la date pour fixer l'ordre d'exécution.
- L1 `use laravel::db::Transaction;` : importe le type de la transaction (tout ou rien) fournie à la migration. *(modules)*
- L3 `pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()>` : fonction **asynchrone** (elle attend la base). `&mut` = emprunt **modifiable** de la transaction (on ne la possède pas). `'_` est une durée de vie laissée au compilateur. Elle renvoie un `Result` : `Ok(())` (rien d'utile) ou une erreur.
- L4-5 `tx.schema().alter("users", |table| { ... })` : modifie la table existante `users`. `|table| {...}` est une **closure** (fonction anonyme) qui reçoit le plan de la table.
- L6 `table.boolean("is_admin").default(false);` : ajoute une colonne booléenne valant `false` par défaut.
- L8 `.await` : attend la fin. Pas de `;` : le `Result` est renvoyé tel quel (équivalent d'un `?` suivi de `Ok(())`).

## `database/migrations/2026_12_09_000002_create_videos_table.rs`
- L1 : importe aussi `col`, qui désigne une colonne dans une condition.
- L5 `.create("videos", |table| {` : crée la table.
- L6 `table.id();` : clé primaire entière auto-incrémentée (`i64`).
- L7 : `public_id`, un **UUID unique**. C'est l'identifiant exposé dans les URL (on ne montre pas l'`id` numérique).
- L8-11 : `user_id` référence `users` (`constrained()`), avec `restrict_on_delete()` : la base **refuse** de supprimer un utilisateur qui a des vidéos.
- L12 : légende, 300 caractères max, facultative (`nullable`).
- L13-15 : `status` restreint à trois valeurs, `processing` par défaut.
- L16-19 : raison d'échec, durée en ms, largeur, hauteur : tous facultatifs (inconnus tant que la vidéo n'est pas analysée).
- L20 `big_integer("size_bytes")` : 64 bits, **obligatoire** (pas de `nullable`).
- L21-22 : compteurs à 0 par défaut.
- L23-25 : dates facultatives de masquage, suppression, purge. L26 : `created_at`/`updated_at`.
- L28-29 `table.check(nom, col("like_count").ge(0))` : contrainte **CHECK** : un compteur ne peut jamais être négatif, même si le code se trompe.
- L30-31 : **index composites** pour accélérer le fil (statut + date + id) et la liste d'un utilisateur.

## `src/media/paths.rs` : le plan des fichiers
- L1-3 `//!` : documentation du module.
- L5 `use laravel::str::Uuid;` : importe le type UUID. *(modules)*
- L8 `pub const VIDEOS_DISK: &str = "videos";` : constante publique de texte `&str` (emprunt d'un texte fixe). Un seul endroit pour le nom du disque.
- L11 `#[derive(Debug, Clone, PartialEq, Eq)]` : affichage debug, copie, comparaison `==` générés automatiquement.
- L12-16 `pub struct VideoPaths` : **struct** de trois `String` publiques (chemin de l'envoi brut, de la vidéo finale, de l'affiche).
- L18 `impl VideoPaths {` : bloc de méthodes.
- L19 `pub fn for_video(public_id: &Uuid) -> VideoPaths` : prend l'UUID **par emprunt** (`&`, on ne le consomme pas) et renvoie une struct neuve.
- L20-24 : construit la struct ; `format!("{public_id}/upload")` fabrique un `String` en insérant l'UUID. La dernière expression (sans `;`) est la valeur renvoyée. Aucun nom de fichier client n'entre jamais dans un chemin.

## `src/media/mod.rs`
- L4-6 : `pub mod paths;` (nouveau), `probe`, `rules` : chaque ligne dit à Rust de charger le fichier du même nom. *(modules)*

## `src/config/filesystems.rs` et `src/config/mod.rs`
- `filesystems.rs` L1-2 : imports (types de config, `Env` = variables d'environnement).
- L4 `#[config::section]` : enregistre la fonction suivante comme section de configuration.
- L5 `fn filesystems(env: &Env) -> Filesystems` : reçoit l'environnement par emprunt, renvoie la config.
- L6 `let mut filesystems = Filesystems::from_env(env);` : part des disques par défaut ; `mut` car on va la modifier.
- L8 `add_disk("videos", LocalDisk::new("storage/app/videos"))` : ajoute le disque local `videos`.
- L10 : renvoie la config (expression finale).
- `mod.rs` L3 `mod filesystems;` : sans cette ligne le fichier serait ignoré.

## `src/models/video.rs`
- L1-5 : imports (types de modèle, `Uuid`, `Timestamp`, serde pour lire/écrire l'enum).
- L7 `use crate::models::User;` : `crate::` = racine de notre bibliothèque.
- L9 `#[derive(...)]` : `Copy` (copie bon marché), `Enum` (stockage en texte dans la base).
- L10 : chaque variante est stockée en minuscules (`processing`).
- L11-15 `pub enum VideoStatus` : **enum** = une valeur parmi `Processing`, `Ready`, `Failed`.
- L17 `#[model(route_key = "public_id")]` : struct = ligne de la table ; dans les URL le modèle sera retrouvé par `public_id`.
- L18-38 : un champ par colonne. `i64` (clé), `u64` (même type que `User::id`, d'où `user_id: u64`), `Uuid`, `Option<...>` pour les colonnes `nullable` (**Option** : valeur ou `None`), `i32` pour les entiers 32 bits, `Timestamp` pour les dates.
- L23, 30, 32 `#[default]` : la base fournit une valeur par défaut, on peut omettre le champ à la création.
- L40-41 `#[belongs_to] pub user: BelongsTo<User>` : relation « une vidéo appartient à un utilisateur ».
- L44-49 `impl Video` / `is_publicly_visible(&self) -> bool` : `&self` = emprunt en lecture. Vrai seulement si prête **et** `hidden_at`/`deleted_at` sont `None` (`is_none()`).
- L51-52 `#[factory(Video)] pub struct VideoFactory;` : struct sans champ qui fabrique des vidéos de test.
- L55 `definition(fake: &mut Faker)` : valeurs par défaut ; `&mut` car le générateur aléatoire change d'état.
- L56-61 `create!(Video {...})` : `public_id` neuf (UUID v7), un utilisateur créé automatiquement, une légende bidon, 1 000 000 octets.
- L64-72 `ready` : état « prête » avec durée et dimensions. `self` est consommé et renvoyé (style « builder » : on chaîne `.ready().hidden()`).
- L74-80 `failed`, L82-84 `hidden`, L86-88 `deleted` : mêmes principes.

## `src/models/user.rs` (modifié)
- L3 : import de `HasMany`. L6 : import de `Video`.
- L19-20 : `#[default] pub is_admin: bool` : correspond à la nouvelle colonne.
- L24-25 `#[has_many] pub videos: HasMany<Video>` : relation inverse « un utilisateur a plusieurs vidéos ».

## `src/models/mod.rs`
- L2 `mod video;` ; L5 `pub use video::{Video, VideoFactory, VideoStatus};` : ré-exporte les noms pour écrire `app::models::Video`. *(modules)*

## `tests/videos_model.rs`
- L1-4 : imports (`app` est notre bibliothèque).
- L6 `#[laravel::test]` : test avec application et base isolées. `async fn ... -> laravel::Result<()>` : le test peut échouer avec `?`. `_app` : paramètre requis mais inutilisé (le `_` évite l'avertissement).
- L8 `Video::factory().create().await?` : crée une vidéo ; `?` propage une erreur éventuelle.
- L10-13 : `assert_eq!` / `assert!` font échouer le test si faux. L14 `Ok(())` : succès.
- L17-24 : une vidéo `ready()` est visible. L26-37 : masquée, supprimée ou en échec : jamais visible ; `failure_reason.is_some()` vérifie l'`Option`.
- L39-46 `assert_ne!` : deux vidéos ont des `public_id` différents.
- L48-56 `#[test]` : test synchrone ordinaire. `&id` emprunte l'UUID. `{id}` dans `format!` doit reproduire exactement les chemins attendus.
- L58-65 : `for_(Video::user, &user)` rattache la vidéo à `user`. `user.delete()` **consomme** `user` (ownership) ; `.is_err()` attend l'erreur causée par `restrict_on_delete`.
- L67-70 `storage::disk(VIDEOS_DISK).is_ok()` : le disque est bien configuré.
