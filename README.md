<p align="center"><a href="https://laravel.com" target="_blank"><img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="400" alt="Laravel Logo"></a></p>

## About Laravel

Laravel for Rust is a full-stack web framework built for ambitious applications. We believe building software should be a productive, rewarding experience from day one. Laravel gives you everything you need out of the box by handling the foundational pieces of modern web development, such as:

- [Simple, fast routing engine](https://laravel.com/rust/docs/routing).
- Modern frontends in React or Vue with [Inertia](https://laravel.com/rust/docs/inertia).
- Expressive [request validation](https://laravel.com/rust/docs/validation).
- Multiple back-ends for [session](https://laravel.com/rust/docs/session) and [cache](https://laravel.com/rust/docs/cache) storage.
- Expressive, intuitive [database ORM](https://laravel.com/rust/docs/models).
- Database agnostic [schema migrations](https://laravel.com/rust/docs/migrations).
- [Robust background job processing](https://laravel.com/rust/docs/queues).
- [Concurrent task management](https://laravel.com/rust/docs/tasks).
- [Durable, fault-tolerant workflows](https://laravel.com/rust/docs/workflows).
- [Real-time event broadcasting](https://laravel.com/rust/docs/broadcasting).

Laravel is accessible, powerful, and provides tools required for large, robust applications.

## Learning Laravel

Laravel for Rust has extensive and thorough [documentation](https://laravel.com/rust/docs), making it a breeze to get started with the framework. If you're new to Laravel for Rust, start with the [installation guide](https://laravel.com/rust/docs/installation).

## Lancer l'application dans Docker

```bash
# Démarre l'app, les workers (`worker` et `media-worker`), le scheduler et son propre Postgres (app sur http://localhost:8080)
docker compose -f docker-compose.prod.yml up -d --build

# Arrête la stack (base et vidéos conservées ; `down -v` efface TOUT, voir « Sauvegarde »)
docker compose -f docker-compose.prod.yml down

# Démarre uniquement le Postgres de dev (port 5432), pour travailler sous Windows avec `cargo run`
docker compose up -d
```

L'application Docker a sa propre base de données, distincte de celle du développement. Elle nécessite le fichier non versionné `.env.docker`. Pour le recréer :

1. Copier `.env.example` vers `.env.docker`.
2. Générer une nouvelle `APP_KEY` avec `cargo run --quiet -- key:generate --show`.
3. Choisir un mot de passe alphanumérique pour la base (`POSTGRES_PASSWORD`).
4. Renseigner `POSTGRES_USER=mon_app`, `POSTGRES_DB=mon_app` et `DATABASE_URL=postgres://mon_app:<mot_de_passe>@postgres:5432/mon_app`.
5. Renseigner `APP_URL=http://localhost:8080`, `SERVER_HOST=0.0.0.0`, `SERVER_PORT=8000`, `APP_ENV=production` et `APP_DEBUG=false`.

## Vidéos, sauvegarde et restauration

Les vidéos envoyées vivent dans le volume Docker `media` (monté sur `/app/storage/app/videos`), la base dans le volume `pgdata`. Ces volumes survivent à `down`, à `up --build` et à un redémarrage. Seul le `media-worker` traite les vidéos (ffmpeg), un envoi à la fois.

> **ATTENTION : `docker compose -f docker-compose.prod.yml down -v` SUPPRIME `pgdata` ET `media`, donc la base et TOUTES les vidéos, sans retour possible.** N'utilisez jamais `-v` sans sauvegarde récente.

Les commandes ci-dessous fonctionnent dans PowerShell comme dans bash, depuis la racine du projet. Elles n'utilisent aucune redirection `>` (PowerShell abîme les fichiers binaires) : les fichiers sont copiés avec `docker compose cp` ou écrits par un conteneur. Le projet Compose s'appelle `mon-app-prod`, donc le volume est `mon-app-prod_media`.

```bash
# Sauvegarde : base de données (format compressé) puis volume media, dans ./sauvegarde
mkdir sauvegarde
docker compose -f docker-compose.prod.yml exec postgres sh -c 'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc -f /tmp/db.dump'
docker compose -f docker-compose.prod.yml cp postgres:/tmp/db.dump ./sauvegarde/db.dump
docker run --rm -v mon-app-prod_media:/data:ro -v "$PWD/sauvegarde:/backup" debian:trixie-slim tar czf /backup/media.tar.gz -C /data .

# Restauration (voir l'avertissement ci-dessous) : arrêter ceux qui écrivent, restaurer, redémarrer
docker compose -f docker-compose.prod.yml stop app worker media-worker scheduler
docker compose -f docker-compose.prod.yml cp ./sauvegarde/db.dump postgres:/tmp/db.dump
docker compose -f docker-compose.prod.yml exec postgres sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --clean --if-exists --single-transaction /tmp/db.dump'
docker run --rm -v mon-app-prod_media:/data -v "$PWD/sauvegarde:/backup:ro" debian:trixie-slim sh -c 'tar xzf /backup/media.tar.gz -C /data && chown -R 10001:10001 /data'
docker compose -f docker-compose.prod.yml up -d --wait

# Espace disque : taille des volumes, puis des vidéos et du disque vus par l'app
docker system df -v
docker compose -f docker-compose.prod.yml exec app sh -c 'du -sh /app/storage/app/videos; df -h /app/storage/app/videos'
```

**ATTENTION, la restauration REMPLACE les données actuelles.**
- `--clean` supprime toutes les tables existantes avant de recréer celles de la sauvegarde : tout ce qui a été ajouté dans la base depuis la sauvegarde est perdu.
- Les vidéos de l'archive sont **ajoutées** au volume sans le vider : une vidéo envoyée depuis la sauvegarde reste sur le disque comme fichier orphelin (plus aucune ligne de la base n'y renvoie, elle prend de la place pour rien).
- Avant de restaurer, faites **d'abord une sauvegarde de l'état actuel** avec les commandes de sauvegarde, dans **un autre dossier** (par exemple `sauvegarde-avant-restauration` à la place de `sauvegarde`) : une deuxième sauvegarde dans le même dossier écraserait la première, celle que vous voulez restaurer.
- Il faut arrêter `app`, `worker`, `media-worker` et `scheduler` avant (première commande) : ils écrivent dans la base et dans le volume ; `postgres` reste démarré. La dernière commande les redémarre et attend qu'ils soient prêts.
- `--single-transaction` (qui implique `--exit-on-error`) fait tout ou rien : à la première erreur, `pg_restore` s'arrête et annule tout, la base garde son état d'avant. Si la commande affiche une erreur, ne continuez pas : corrigez, puis relancez.

Les dossiers `sauvegarde*` contiennent des données personnelles : ne les versionnez pas et copiez-les hors de la machine.

## Code of Conduct

In order to ensure that the Laravel community is welcoming to all, please review and abide by the [Code of Conduct](https://laravel.com/docs/contributions#code-of-conduct).

## Security Vulnerabilities

Please review [our security policy](https://github.com/laravel/rust/security/policy) on how to report security vulnerabilities.

## License

Laravel for Rust is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).
