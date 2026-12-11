# Leçon étape 1 – tâche 8 : Docker, volume `media` et file `media`

Objectif : l'application tourne dans Docker **avec ffmpeg**, les vidéos envoyées sont **permanentes** (elles survivent à un redémarrage et à une reconstruction de l'image), et un **worker dédié** traite les vidéos, un envoi à la fois. Aucune ligne de Rust ne change : on modifie seulement la configuration.

> État : les fichiers sont écrits et `docker compose config --quiet` les accepte. Le build de l'image, le démarrage de la stack et les essais dans le navigateur sont faits **ensuite par le contrôleur** : cette leçon ne dit pas qu'ils marchent.

Vocabulaire :
- **Image** : le « moule » d'une application (programme + fichiers). **Conteneur** : une copie en cours d'exécution de cette image. On jette un conteneur et on en recrée un ; **tout ce qui est écrit dans le conteneur disparaît**.
- **Volume** : un dossier géré par Docker, **en dehors** des conteneurs. On le « monte » à un endroit du conteneur (ici `/app/storage/app/videos`). Le conteneur lit et écrit dedans comme dans un dossier normal, mais les fichiers restent quand le conteneur est supprimé et recréé. C'est ce qui rend les vidéos permanentes.
- **File (queue)** : une liste de travaux à faire en arrière-plan. **Worker** : un programme qui prend les travaux de la file un par un.

## Les grandes idées
1. **Un conteneur est jetable, un volume ne l'est pas.** Sans volume, une vidéo écrite dans `storage/app/videos` disparaîtrait à la prochaine reconstruction. Avec le volume `media`, elle reste.
2. **Pourquoi un worker à part pour les vidéos ?** ffmpeg est **lourd** (processeur et mémoire) et **long** (jusqu'à 2 minutes par vidéo). Si le worker normal s'en occupait, un envoi de vidéo bloquerait les petits travaux (e-mails, nettoyages) qui attendraient derrière. On sépare donc : `worker` ne lit que la file `default`, `media-worker` ne lit que la file `media`, et avec `--concurrency=1` il ne traite **qu'une vidéo à la fois**. Dix envois simultanés ne lancent pas dix ffmpeg qui saturent la machine : ils font la queue.
3. **Arrêter proprement.** Quand Docker arrête un conteneur, il envoie `SIGTERM` (« termine ») puis, après un délai (10 s par défaut), `SIGKILL` (coupure brutale). Le worker, à `SIGTERM`, ne prend plus de travail mais **finit celui en cours**. Il faut donc un délai plus long que le travail : sinon Docker coupe ffmpeg en plein milieu.
4. **Les droits comptent.** Le conteneur tourne sous l'utilisateur `app` (uid 10001), pas `root`. Le dossier des vidéos doit lui appartenir, sinon l'envoi échoue avec « permission refusée ».
5. **Ne jamais mettre les vidéos dans une image ni dans git.** Une image est partagée et copiée ; le dépôt est public.

## `Dockerfile` (3 lignes touchées)
- L22 `&& apt-get install -y --no-install-recommends ca-certificates curl ffmpeg \` : on ajoute **`ffmpeg`** (qui fournit aussi `ffprobe`) à la liste des paquets Debian installés dans l'image finale. C'est le seul endroit où ffmpeg est nécessaire : le job `ProcessVideo` l'appelle au moment de la préparation d'une vidéo. Pas de nouvelle dépendance Rust.
- L29 `RUN mkdir -p /app/storage/app/videos \` : on **crée** le dossier des vidéos. `-p` : crée aussi les dossiers parents et ne se plaint pas s'il existe déjà. Le `\` en fin de ligne continue la commande sur la ligne suivante.
- L30-32 `&& groupadd … && useradd … && chown -R app:app /app/storage` : (lignes existantes, `&&` = « puis, si ça a réussi »). Le `chown` donne tout `/app/storage` à l'utilisateur `app`, **y compris le dossier créé en L29**. L'ordre compte : le `mkdir` doit venir **avant** le `chown`, sinon le dossier appartiendrait à `root`.
- Pourquoi ça sert au volume : au **premier** démarrage, quand un volume neuf est vide, Docker y copie le contenu et les droits du dossier de l'image. Le volume `media` hérite donc d'un dossier appartenant à `app`.

## `.dockerignore` (2 lignes ajoutées)
Ce fichier liste ce que `COPY . .` et `COPY storage ./storage` ne doivent **pas** envoyer dans l'image.
- L10 `storage/app/videos` : les vidéos envoyées pendant le développement n'entrent jamais dans une image (poids énorme, et ce sont des données d'utilisateurs).
- L15 `sauvegarde*` : les dossiers de sauvegarde du README (`sauvegarde`, `sauvegarde-avant-restauration`… ; `*` = n'importe quelle suite de caractères) n'entrent pas non plus dans une image.

## `.gitignore` (1 ligne ajoutée)
- L24 `/sauvegarde*` : les dossiers de sauvegarde ne sont pas versionnés (le dépôt est public). Les vidéos de développement, elles, étaient **déjà** exclues : `storage/app/.gitignore` contient `*` (tout est ignoré sauf lui-même). On l'a vérifié avec `git check-ignore -v storage/app/videos/x.mp4`.

## `docker-compose.prod.yml`
Rappel : `x-app: &app` (L3) est un **modèle** de réglages communs (image, `.env.docker`, journaux, `depends_on`). Chaque service écrit `<<: *app` pour le reprendre, puis ajoute ses propres clés. Le modèle ne contient **pas** `volumes` : chaque service choisit lui-même ce qu'il monte.
- L40-41 (service `app`) `volumes: - media:/app/storage/app/videos` : monte le volume `media` sur le dossier des vidéos. Format `nom_du_volume:chemin_dans_le_conteneur`. L'application y **écrit** les vidéos envoyées et les **lit** pour les diffuser.
- L45 (service `worker`) `command: ['./mon-app', 'queue:work', '--queue=default']` : le worker ne traite plus que la file `default` (avant, il prenait celle par défaut sans le dire).
- L49-50 `volumes: - media:…` : le worker monte aussi `media`. Il n'en a pas besoin pour les travaux `default` aujourd'hui, mais il partage le même dossier de stockage que l'application ; c'est ce que demandait la tâche.
- L54-64 **nouveau service `media-worker`** :
  - L55 `<<: *app` : mêmes image, journaux et `.env.docker` que les autres.
  - L56 `command: ['./mon-app', 'queue:work', '--queue=media', '--concurrency=1']` : ne lit que la file `media` (celle du job `ProcessVideo`, déclaré `queue = "media"`) et **un seul travail à la fois**.
  - L57 `stop_grace_period: 5m` : Docker attend jusqu'à **5 minutes** après `SIGTERM` avant de couper. Le job a un `timeout` de 2 minutes ; la documentation du framework conseille plus du **double** (une dernière tentative qui expire doit encore avoir le temps de noter son échec) : 2 × 2 = 4 minutes, arrondi à 5. Un `docker compose restart` ne tue donc pas un ffmpeg à moitié fini.
  - L58-60 `depends_on` : identique au `worker` : démarre après Postgres et l'application « healthy » (en bonne santé). L'application lance les migrations ; le worker doit attendre qu'elles soient faites.
  - L61-62 `volumes` : le `media-worker` **lit** la vidéo envoyée, **écrit** la version préparée et l'image d'aperçu **dans le volume**. Si le volume n'était pas partagé avec `app`, l'application ne retrouverait pas le résultat.
  - L63-64 `healthcheck: disable: true` : l'image a un test de santé qui appelle `/up` sur le port 8000 ; un worker ne sert pas de page web, on le désactive (sinon il serait « unhealthy » pour rien), comme pour `worker`.
- L66-73 (service `scheduler`) : **inchangé, sans `volumes`**. Il ne lance que les tâches planifiées et ne touche jamais aux vidéos : il n'a pas à voir le volume.
- L75-77 `volumes:` (tout en bas) `pgdata:` (existant) et **`media:`** (nouveau) : la **déclaration** des volumes. Sans elle, Compose refuse les `media:/…` ci-dessus. Docker crée le volume au premier `up`. Son nom réel est préfixé par le projet : `mon-app-prod_media` (le projet s'appelle `mon-app-prod`, L1).

Résumé de qui monte quoi :

| Service | Volume `media` | Rôle |
|---|---|---|
| `postgres` | non (il a `pgdata`) | la base |
| `app` | oui | reçoit et diffuse les vidéos |
| `worker` | oui | file `default` |
| `media-worker` | oui | file `media`, ffmpeg, 1 à la fois |
| `scheduler` | **non** | tâches planifiées |

## `package.json` (1 ligne modifiée)
- L7 `dev:queue` : la commande finit maintenant par `queue:work --queue=default,media` au lieu de `queue:work`. En **développement**, un seul worker lit les deux files (`default` puis `media`, dans cet ordre de priorité) : inutile de lancer deux processus sur sa machine. Sans cela, en local, les vidéos resteraient « En préparation… » pour toujours, car personne ne lirait la file `media`.

## `README.md` (section « Docker » modifiée, section « Vidéos, sauvegarde et restauration » ajoutée)
- L27 : le commentaire parle maintenant des deux workers.
- L30 : le commentaire de `down` dit clairement que `down -v` efface **tout**.
- L45-49 : explication des volumes et **avertissement en gras** : `down -v` supprime `pgdata` **et** `media`, donc la base et **toutes** les vidéos, sans retour.
- L51 : les commandes marchent dans PowerShell comme dans bash. **Aucune redirection `>`** : PowerShell 5 réécrit la sortie en texte (UTF-16) et abîme un fichier binaire, un dump de base ou une archive deviendrait illisible. À la place, on utilise `docker compose cp` (copie fidèle des octets) ou un conteneur qui écrit lui-même le fichier.
- L53-68 le bloc de commandes :
  - L55 `mkdir sauvegarde` : le dossier de destination.
  - L56 `pg_dump … -Fc -f /tmp/db.dump` : fabrique la sauvegarde de la base **dans** le conteneur Postgres. `-Fc` : format compressé. Les `'…'` simples empêchent le shell de ta machine de remplacer `$POSTGRES_USER` : c'est le shell **du conteneur** qui le fait (il connaît cette variable grâce à `.env.docker`).
  - L57 `docker compose … cp postgres:/tmp/db.dump ./sauvegarde/db.dump` : ramène le fichier sur ta machine.
  - L58 `docker run --rm -v mon-app-prod_media:/data:ro -v "$PWD/sauvegarde:/backup" … tar czf …` : lance un conteneur **jetable** (`--rm`) qui voit le volume en **lecture seule** (`:ro`) sous `/data` et ton dossier `sauvegarde` sous `/backup`, et fabrique l'archive `media.tar.gz`. `$PWD` = le dossier courant.
  - L60-65 la **restauration**, dans cet ordre :
    - L61 `docker compose … stop app worker media-worker scheduler` : on **arrête** tout ce qui écrit dans la base ou dans le volume (l'application et les trois workers). `postgres` reste allumé, car c'est lui qu'on restaure. Sans cet arrêt, `pg_restore --clean` supprimerait des tables pendant que les workers les interrogent en boucle (blocage possible, base à moitié restaurée), et `media-worker` pourrait écrire dans le volume pendant que `tar` y extrait l'archive.
    - L62 `cp ./sauvegarde/db.dump postgres:/tmp/db.dump` : copie du dump dans le conteneur Postgres.
    - L63 `pg_restore … --clean --if-exists --single-transaction` : `--clean` supprime les tables existantes avant de les recréer, `--if-exists` évite une erreur si une table n'existe pas encore, et `--single-transaction` exécute **tout en un seul bloc** : à la première erreur (`--exit-on-error`, impliqué), on s'arrête et **rien n'est appliqué**, la base garde son état d'avant. Une restauration ratée n'est donc jamais « à moitié faite ».
    - L64 restauration des vidéos : on dépose l'archive dans le volume, puis `chown -R 10001:10001` remet les droits de l'utilisateur `app`. Sans cette dernière étape, les fichiers appartiendraient à `root` et l'application ne pourrait plus écrire à côté. **`tar` ajoute au volume sans le vider.**
    - L65 `docker compose … up -d --wait` : redémarre les services arrêtés et attend qu'ils soient prêts.
  - L68 `docker system df -v` : la taille de chaque volume. L69 `du -sh` / `df -h` : la taille des vidéos et la place **restante** sur le disque, vues depuis l'application.
- L72-77 **l'avertissement** : la restauration **remplace** les données actuelles. Ce qui a été ajouté dans la base depuis la sauvegarde est perdu (`--clean`). Les vidéos envoyées depuis restent sur le disque comme **fichiers orphelins** (aucune ligne de la base n'y renvoie) : on ne vide volontairement pas le volume, c'est trop dangereux. Il faut donc **sauvegarder l'état actuel avant**, dans **un autre dossier** : une seconde sauvegarde dans `sauvegarde` écraserait celle qu'on veut restaurer.
- L79 : les dossiers `sauvegarde*` contiennent des données personnelles : à copier hors de la machine, jamais dans git.

Les commandes ont été vérifiées pour la **syntaxe** (analyseur bash et analyseur PowerShell, sans erreur), pas exécutées.

## Ce qui reste à vérifier (par le contrôleur)
Construire l'image, démarrer la stack, vérifier `ffprobe`, l'uid 10001 et l'écriture dans le volume, envoyer une vidéo H.264 et une HEVC dans le navigateur, puis `down` / `up` pour prouver la persistance, et `cargo test`.

## À retenir
- Un **conteneur est jetable**, un **volume** garde les données. Ce qui doit durer va dans un volume.
- Un travail lourd a **sa file et son worker** : `--queue=media --concurrency=1`.
- Délai d'arrêt (`stop_grace_period`) > durée du plus long travail, pour ne pas couper ffmpeg en route.
- Donner les droits **dans l'image** (`mkdir` avant `chown`) : le volume neuf les copie.
- **`down -v` efface les volumes.** Sauvegarder avant, sans redirection `>` pour les fichiers binaires.
