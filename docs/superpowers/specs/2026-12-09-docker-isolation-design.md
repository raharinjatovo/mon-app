# Isolation de l'appli dans Docker — conception courte

## Intention
Faire tourner `mon-app` dans Docker de façon réellement isolée du développement local.
Le développement reste sur Windows (Rust, Node, `npm run dev`, `cargo test`).
Docker sert uniquement à exécuter l'appli.

## Problème actuel
- L'appli Docker et le serveur de dev partagent la même base PostgreSQL (même conteneur, même volume, même base `laravel`).
  Un `migrate:fresh` en dev efface les données de l'appli Docker.
- La base est exposée sur le port 5432 de la machine.
- Les conteneurs réutilisent le `.env` de dev, donc la même `APP_KEY`.
- L'appli Docker et `npm run dev` veulent tous les deux le port 8000.

## Objectifs
- Deux environnements qui ne partagent ni base, ni volume, ni réseau, ni configuration.
- Garder 4 conteneurs : `app`, `worker`, `scheduler`, `postgres`.
- Une commande pour lancer l'appli Docker.

## Non-objectifs
- Développer dans Docker (option B écartée).
- Tout mettre dans un seul conteneur.
- Déploiement sur un serveur distant, HTTPS, CI.

## Approches envisagées
1. **Fichier séparé `docker-compose.prod.yml` avec son propre nom de projet** — isolation totale (base, volume, réseau, config). **Choisie** par l'utilisateur.
2. Un seul fichier avec deux profils — même séparation mais plus facile à mélanger par erreur, commandes plus verbeuses.
3. Base partagée, config séparée — ne règle pas le problème de fond.

## Conception
- **`docker-compose.yml` (dev)** : ne garde que le service `postgres` de dev (port 5432, volume `pgdata`, données de dev conservées). Les services `app`, `worker`, `scheduler` en sont retirés.
- **`docker-compose.prod.yml`** (nom de projet `mon-app-prod`) :
  - `postgres` : son propre volume, mot de passe fort, **aucun port publié**, réseau interne.
  - `app` : migrations puis serveur, publié sur **`http://localhost:8080`** *(choix de Claude : 8080 pour pouvoir lancer le dev sur 8000 en même temps)*.
  - `worker` (`queue:work`) et `scheduler` (`schedule:work`) : même image.
  - Configuration lue depuis **`.env.docker`** (et plus le `.env` de dev).
  - `restart: unless-stopped`, logs limités (10 Mo × 3 fichiers par conteneur).
- **`.env.docker`** : généré à partir de `.env.example` avec une nouvelle `APP_KEY`, un mot de passe de base aléatoire, `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL=http://localhost:8080`. Ajouté au `.gitignore` (déjà exclu de l'image par `.dockerignore`).
- **`Dockerfile`** : l'appli tourne avec un utilisateur non-root ; `storage/` lui appartient.
- **Nettoyage** : suppression des anciens conteneurs `app`, `worker`, `scheduler` du projet `mon-app` ; le Postgres de dev et ses données restent.

## Laissé au constructeur
- Détails de syntaxe du compose et du Dockerfile.

## Vérification
- Les 4 conteneurs `mon-app-prod` sont démarrés, `app` est healthy.
- Le compte de test créé en dev **ne peut pas** se connecter sur `localhost:8080`.
- Une inscription sur `localhost:8080` fonctionne et son job est traité par le `worker`.
- Le `scheduler` tourne.
- Le port 5432 n'expose que la base de dev ; la base de l'appli Docker n'est pas accessible depuis Windows.
- `cargo test` passe toujours en dev.

## Commandes cibles
```powershell
docker compose -f docker-compose.prod.yml up -d --build   # lancer l'appli
docker compose -f docker-compose.prod.yml down            # l'arrêter (données gardées)
docker compose up -d                                      # Postgres de dev seulement
```
