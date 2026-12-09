# Isolation de l'appli Docker — plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Faire tourner l'appli Docker dans un projet compose séparé (`mon-app-prod`) qui ne partage rien avec le développement local.

**Architecture:** `docker-compose.yml` ne garde que le Postgres de dev ; un nouveau `docker-compose.prod.yml` (nom de projet `mon-app-prod`) porte `postgres`, `app`, `worker`, `scheduler`, configurés par `.env.docker`. L'image tourne en non-root.

**Tech Stack:** Docker Compose, Dockerfile multi-stage existant, Laravel Rust (`./mon-app` CLI), PostgreSQL 17.

**Spec:** `docs/superpowers/specs/2026-12-09-docker-isolation-design.md`

Le projet n'est pas un dépôt git : pas d'étape de commit.

## Global Constraints

- Nom de projet compose prod : `mon-app-prod`.
- Appli Docker publiée sur `http://localhost:8080` (port conteneur 8000).
- Postgres prod : **aucun port publié**, volume propre.
- Config prod : `.env.docker` avec nouvelle `APP_KEY`, mot de passe DB aléatoire, `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL=http://localhost:8080`.
- `.env.docker` dans `.gitignore` ; déjà exclu de l'image par `.dockerignore` (`.env.*`).
- `restart: unless-stopped` ; logs `json-file` `max-size: 10m`, `max-file: "3"`.
- Postgres de dev conservé tel quel (port 5432, volume `mon-app_pgdata`).

## Review Focus

1. Mot de passe DB contenant `@ : / ?` → casse `DATABASE_URL` : générer en alphanumérique uniquement (Task 2).
2. `app` démarre avant que Postgres accepte les connexions → `depends_on: condition: service_healthy` (Task 3).
3. Utilisateur non-root sans droit d'écriture sur `storage/` → sessions/logs/fichiers échouent : vérifié en Task 1.
4. `docker compose down -v` côté dev ne doit pas toucher les données prod : vérifié en Task 3 (volumes de projets distincts).
5. Redémarrage de la stack prod : les données doivent survivre à `down`/`up` (sans `-v`) : vérifié en Task 3.

---

### Task 1: Image non-root

**Files:**
- Modify: `Dockerfile` (dernier stage)

**Interfaces:**
- Produces: image `mon-app` dont le processus tourne en utilisateur `app` (UID 10001), `/app/storage` lui appartient.

- [ ] **Step 1: Vérifier l'état actuel (doit échouer)**
Run: `docker run --rm --entrypoint id mon-app -u`
Expected: `0` (root) — la cible est différente de 0.

- [ ] **Step 2: Dans le dernier stage du `Dockerfile`**, créer l'utilisateur système `app` (UID/GID 10001, sans shell de login), `chown -R app:app /app/storage`, puis `USER app` avant `CMD`.

- [ ] **Step 3: Reconstruire et vérifier**
Run: `docker build -t mon-app .` puis `docker run --rm --entrypoint id mon-app -u`
Expected: `10001`
Run: `docker run --rm --entrypoint sh mon-app -c "touch storage/.w && echo ok"`
Expected: `ok`

---

### Task 2: Configuration `.env.docker`

**Files:**
- Create: `.env.docker` (non versionné)
- Modify: `.gitignore` (ajouter `.env.docker`)

**Interfaces:**
- Produces: `.env.docker` contenant `POSTGRES_PASSWORD=<pw>` et `DATABASE_URL=postgres://mon_app:<pw>@postgres:5432/mon_app`, consommés par Task 3.

- [ ] **Step 1: Générer `.env.docker`** à partir de `.env.example`, avec :
  - `APP_KEY` = sortie de `cargo run --quiet -- key:generate --show` (exécuté sur l'hôte),
  - mot de passe de 32 caractères alphanumériques `[A-Za-z0-9]` (Review Focus 1),
  - `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL=http://localhost:8080`, `SERVER_HOST=0.0.0.0`, `SERVER_PORT=8000`,
  - `DB_CONNECTION=postgres`, `POSTGRES_USER=mon_app`, `POSTGRES_DB=mon_app`, `POSTGRES_PASSWORD=<pw>`, `DATABASE_URL` ci-dessus.
  Écrire en UTF-8 **sans BOM**.

- [ ] **Step 2: Vérifier**
Run: `Select-String .env.docker -Pattern '^APP_KEY=base64:'` → 1 ligne ; la valeur diffère de celle de `.env`.
Run: `Select-String .gitignore -Pattern '^\.env\.docker$'` → 1 ligne.

---

### Task 3: Séparer les deux compose et démarrer la stack prod

**Files:**
- Create: `docker-compose.prod.yml`
- Modify: `docker-compose.yml` (ne garder que `postgres` + volume `pgdata`)

**Interfaces:**
- Consumes: image de Task 1, `.env.docker` de Task 2.
- Produces: services `postgres`, `app`, `worker`, `scheduler` du projet `mon-app-prod`.

- [ ] **Step 1: Retirer l'ancienne stack** (garde le Postgres de dev et ses données)
Run: `docker compose --profile app rm -sf app worker scheduler`
Expected: les conteneurs `mon-app-app-1`, `-worker-1`, `-scheduler-1` n'existent plus ; `mon-app-postgres-1` tourne.

- [ ] **Step 2: Réduire `docker-compose.yml`** au seul service `postgres` (inchangé) et au volume `pgdata`.

- [ ] **Step 3: Écrire `docker-compose.prod.yml`** :
  - `name: mon-app-prod` ;
  - bloc commun (ancre YAML) pour `app`/`worker`/`scheduler` : `build: .`, `image: mon-app`, `env_file: .env.docker`, `restart: unless-stopped`, logging limité, `depends_on.postgres.condition: service_healthy` ;
  - `postgres` : `postgres:17-alpine`, `env_file: .env.docker`, volume `pgdata`, healthcheck `pg_isready -U mon_app -d mon_app`, **sans `ports`** ;
  - `app` : commande `sh -c './mon-app migrate --force && exec ./mon-app'`, `ports: ["8080:8000"]` ;
  - `worker` : `['./mon-app', 'queue:work']`, healthcheck désactivé ;
  - `scheduler` : `['./mon-app', 'schedule:work']`, healthcheck désactivé.

- [ ] **Step 4: Démarrer**
Run: `docker compose -f docker-compose.prod.yml up -d --build --wait`
Expected: `app` healthy ; `docker compose -f docker-compose.prod.yml ps` montre 4 services `running`.

- [ ] **Step 5: Vérifier l'isolation et le fonctionnement**
- `docker port mon-app-prod-postgres-1` → vide (Review Focus).
- `docker compose ps` (dev) → seul `postgres` publié sur `5432`.
- Navigateur sur `http://localhost:8080/login` : `test@example.test` / `local-dev-pass-123` → erreur d'identifiants.
- Inscription d'un compte de test sur `:8080` → dashboard ; `docker compose -f docker-compose.prod.yml logs worker` contient `welcome message sent`.
- `docker compose -f docker-compose.prod.yml logs scheduler` contient `Running scheduled tasks every minute`.

- [ ] **Step 6: Persistance (Review Focus 4 et 5)**
Run: `docker compose -f docker-compose.prod.yml down` puis `up -d --wait` → le compte créé au Step 5 se connecte toujours.
Run: `docker volume ls` → `mon-app_pgdata` et `mon-app-prod_pgdata` distincts.

- [ ] **Step 7: Le dev fonctionne toujours**
Run: `cargo test`
Expected: 10 tests passés.
