#!/usr/bin/env bash
set -Eeuo pipefail

: "${DEPLOY_SHA:?DEPLOY_SHA is required}"

ENV_FILE="${ENV_FILE:-.env.production}"
COMPOSE_FILE="${COMPOSE_FILE:-docker-compose.hostinger.yml}"
SERVICE="principles"
CONTAINER="principles-web"
IMAGE="principles-council-principles:latest"
DATA_NETWORK="principles-data"
DB_CONTAINER="principles-postgres"
DB_VOLUME="principles-postgres-data"
DB_BACKUP_VOLUME="principles-postgres-backups"
DB_IMAGE="postgres:16-bookworm"
short_sha="${DEPLOY_SHA:0:12}"

fail() {
  printf '%s\n' "$1" >&2
  exit 1
}

read_env() {
  local name="$1"
  sed -n "s/^${name}=//p" "$ENV_FILE" | tail -n 1
}

set_env_value() {
  local name="$1"
  local value="$2"
  local temp
  temp="$(mktemp)"
  grep -v "^${name}=" "$ENV_FILE" > "$temp" || true
  printf '%s=%s\n' "$name" "$value" >> "$temp"
  cat "$temp" > "$ENV_FILE"
  rm -f "$temp"
}

set_env_if_missing() {
  local name="$1"
  local value="$2"
  if ! grep -Eq "^${name}=.+$" "$ENV_FILE"; then
    set_env_value "$name" "$value"
  fi
}

canary_container=""
release_container=""
migration_container=""
restore_database=""
old_backup=""
cleanup() {
  if [ -n "$migration_container" ]; then
    docker rm -f "$migration_container" >/dev/null 2>&1 || true
  fi
  if [ -n "$canary_container" ]; then
    docker rm -f "$canary_container" >/dev/null 2>&1 || true
  fi
  if [ -n "$release_container" ]; then
    docker rm -f "$release_container" >/dev/null 2>&1 || true
  fi
  if [ -n "$old_backup" ] && docker inspect "$old_backup" >/dev/null 2>&1; then
    if ! docker inspect "$CONTAINER" >/dev/null 2>&1; then
      docker rename "$old_backup" "$CONTAINER" >/dev/null || true
    fi
  fi
  if [ -n "$restore_database" ] && [ -n "${postgres_password:-}" ] && [ -n "${postgres_user:-}" ]; then
    docker run --rm \
      --network "$DATA_NETWORK" \
      -e "PGPASSWORD=$postgres_password" \
      "$DB_IMAGE" \
      dropdb --if-exists -h "$DB_CONTAINER" -U "$postgres_user" "$restore_database" \
      >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

test -f "$ENV_FILE" || fail "$ENV_FILE is required."
test -f "$COMPOSE_FILE" || fail "$COMPOSE_FILE is required."
test -f scripts/smoke-production.mjs || fail "Production smoke script is missing."
test -f db/migrations/0001_secure_platform_kernel.sql || fail "Phase 1 migration is missing."
for required_var in ANYTHINGLLM_BASE_URL ANYTHINGLLM_API_KEY ANYTHINGLLM_LIBRARY_WORKSPACE LITELLM_API_KEY LITELLM_BASE_URL LITELLM_MODEL SMOKE_EMAIL SMOKE_PASSWORD BREVO_API_KEY BREVO_SENDER_EMAIL; do
  grep -Eq "^${required_var}=.+$" "$ENV_FILE" || fail "${required_var} is required in $ENV_FILE."
done

if ! grep -Eq '^POSTGRES_PASSWORD=.+$' "$ENV_FILE"; then
  generated_password="$(od -An -N32 -tx1 /dev/urandom | tr -d ' \n')"
  [ -n "$generated_password" ] || fail 'Could not generate database password.'
  set_env_value POSTGRES_PASSWORD "$generated_password"
  unset generated_password
  printf '%s\n' 'Generated persistent Postgres credential.'
fi

if ! grep -Eq '^AUTH_BOOTSTRAP_SECRET=.+$' "$ENV_FILE"; then
  bootstrap_secret="$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')"
  [ -n "$bootstrap_secret" ] || fail 'Could not generate bootstrap setup key.'
  set_env_value AUTH_BOOTSTRAP_SECRET "$bootstrap_secret"
  unset bootstrap_secret
  printf '%s\n' 'Generated persistent bootstrap setup key.'
fi

# Phase 1 owns a dedicated Postgres topology. Clear/replace legacy V2 database
# routing so stale server env cannot silently point the new kernel at an old DB.
set_env_value DATABASE_URL ''
set_env_value POSTGRES_HOST "$DB_CONTAINER"
set_env_value POSTGRES_PORT '5432'
set_env_value POSTGRES_DB 'principles'
set_env_value POSTGRES_USER 'principles'
set_env_value AUTH_SIGNUP_MODE 'bootstrap'
set_env_value APP_ORIGIN 'https://principles.me'

docker network inspect coolify >/dev/null
if ! docker network inspect "$DATA_NETWORK" >/dev/null 2>&1; then
  docker network create --internal "$DATA_NETWORK" >/dev/null
fi
docker volume create "$DB_VOLUME" >/dev/null
docker volume create "$DB_BACKUP_VOLUME" >/dev/null

postgres_user="$(read_env POSTGRES_USER)"
postgres_db="$(read_env POSTGRES_DB)"
postgres_password="$(read_env POSTGRES_PASSWORD)"
[ -n "$postgres_user" ] || fail 'POSTGRES_USER is missing.'
[ -n "$postgres_db" ] || fail 'POSTGRES_DB is missing.'
[ -n "$postgres_password" ] || fail 'POSTGRES_PASSWORD is missing.'

if ! docker inspect "$DB_CONTAINER" >/dev/null 2>&1; then
  docker image inspect "$DB_IMAGE" >/dev/null 2>&1 || docker pull "$DB_IMAGE" >/dev/null
  docker create \
    --name "$DB_CONTAINER" \
    --restart unless-stopped \
    --network "$DATA_NETWORK" \
    -e "POSTGRES_USER=$postgres_user" \
    -e "POSTGRES_DB=$postgres_db" \
    -e "POSTGRES_PASSWORD=$postgres_password" \
    -v "$DB_VOLUME:/var/lib/postgresql/data" \
    --health-cmd "pg_isready -U $postgres_user -d $postgres_db" \
    --health-interval 5s \
    --health-timeout 4s \
    --health-retries 20 \
    "$DB_IMAGE" >/dev/null
fi

if [ "$(docker inspect -f '{{.State.Status}}' "$DB_CONTAINER")" != 'running' ]; then
  docker start "$DB_CONTAINER" >/dev/null
fi

db_networks=" $(docker inspect -f '{{range $net, $cfg := .NetworkSettings.Networks}}{{$net}} {{end}}' "$DB_CONTAINER") "
case "$db_networks" in
  *" $DATA_NETWORK "*) ;;
  *) docker network connect "$DATA_NETWORK" "$DB_CONTAINER" >/dev/null ;;
esac

wait_for_health() {
  local name="$1"
  local state=""
  local health=""
  for _attempt in $(seq 1 60); do
    state="$(docker inspect -f '{{.State.Status}}' "$name" 2>/dev/null || true)"
    health="$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}missing{{end}}' "$name" 2>/dev/null || true)"
    if [ "$state" = 'running' ] && [ "$health" = 'healthy' ]; then
      return 0
    fi
    if [ "$state" = 'exited' ] || [ "$state" = 'dead' ]; then
      return 1
    fi
    sleep 2
  done
  return 1
}

wait_for_health "$DB_CONTAINER" || fail 'Postgres did not become healthy.'
printf 'DEPLOY_DATABASE_READY=1\n'

# Snapshot the durable store before each migration. Keep seven pre-migration
# dumps in a separate named volume so application rollback never deletes them.
docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  -v "$DB_BACKUP_VOLUME:/backups" \
  "$DB_IMAGE" \
  pg_dump -h "$DB_CONTAINER" -U "$postgres_user" -d "$postgres_db" \
    -Fc -f "/backups/pre-${short_sha}.dump"
docker run --rm \
  -v "$DB_BACKUP_VOLUME:/backups" \
  "$DB_IMAGE" \
  sh -c 'ls -1t /backups/pre-*.dump 2>/dev/null | tail -n +8 | xargs -r rm -f'
printf 'DEPLOY_DATABASE_BACKUP_READY=1\n'

# A dump is not proof of recoverability. Restore the exact fresh snapshot into
# an isolated temporary database and query the restored schema before allowing
# production migrations to begin.
restore_database="principles_restore_${short_sha}"
docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  "$DB_IMAGE" \
  dropdb --if-exists -h "$DB_CONTAINER" -U "$postgres_user" "$restore_database" >/dev/null
docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  "$DB_IMAGE" \
  createdb -T template0 -h "$DB_CONTAINER" -U "$postgres_user" "$restore_database"
docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  -v "$DB_BACKUP_VOLUME:/backups" \
  "$DB_IMAGE" \
  pg_restore --exit-on-error --no-owner --no-privileges \
    -h "$DB_CONTAINER" -U "$postgres_user" -d "$restore_database" \
    "/backups/pre-${short_sha}.dump"
restore_migration_count="$(docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  "$DB_IMAGE" \
  psql -h "$DB_CONTAINER" -U "$postgres_user" -d "$restore_database" \
    -Atc 'SELECT count(*) FROM schema_migrations;')"
restore_table_count="$(docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  "$DB_IMAGE" \
  psql -h "$DB_CONTAINER" -U "$postgres_user" -d "$restore_database" \
    -Atc "SELECT count(*) FROM pg_tables WHERE schemaname = 'public';")"
[[ "$restore_migration_count" =~ ^[1-9][0-9]*$ ]] || fail 'Restored backup has no migration history.'
[[ "$restore_table_count" =~ ^[1-9][0-9]*$ ]] || fail 'Restored backup has no public tables.'
docker run --rm \
  --network "$DATA_NETWORK" \
  -e "PGPASSWORD=$postgres_password" \
  "$DB_IMAGE" \
  dropdb -h "$DB_CONTAINER" -U "$postgres_user" "$restore_database"
restore_database=""
printf 'DEPLOY_DATABASE_RESTORE_DRILL=1 migrations=%s tables=%s\n' \
  "$restore_migration_count" "$restore_table_count"
unset postgres_password

APP_VERSION="$DEPLOY_SHA" docker compose -f "$COMPOSE_FILE" build "$SERVICE"

migration_container="principles-migrate-${short_sha}"
docker rm -f "$migration_container" >/dev/null 2>&1 || true
docker create \
  --name "$migration_container" \
  --env-file "$ENV_FILE" \
  --network "$DATA_NETWORK" \
  "$IMAGE" node scripts/migrate.mjs >/dev/null
docker start -a "$migration_container"
migration_exit="$(docker inspect -f '{{.State.ExitCode}}' "$migration_container")"
[ "$migration_exit" = '0' ] || fail 'Database migration failed.'
docker rm -f "$migration_container" >/dev/null
migration_container=""
printf 'DEPLOY_MIGRATIONS_READY=1\n'

create_app_container() {
  local name="$1"
  shift
  docker create \
    --name "$name" \
    --env-file "$ENV_FILE" \
    -e "APP_VERSION=$DEPLOY_SHA" \
    --add-host 'host.docker.internal:host-gateway' \
    --network coolify \
    "$@" \
    "$IMAGE" >/dev/null
  docker network connect "$DATA_NETWORK" "$name" >/dev/null
  docker start "$name" >/dev/null
}

canary_container="principles-canary-${short_sha}"
docker rm -f "$canary_container" >/dev/null 2>&1 || true
create_app_container "$canary_container"
wait_for_health "$canary_container" || fail 'Canary container did not become healthy.'
docker exec "$canary_container" \
  node scripts/smoke-production.mjs http://127.0.0.1:3000
printf 'DEPLOY_CANARY_SMOKE=1\n'
docker rm -f "$canary_container" >/dev/null
canary_container=""

current_priority=""
if docker inspect "$CONTAINER" >/dev/null 2>&1; then
  current_priority="$(docker inspect -f '{{index .Config.Labels "principles.deploy.priority"}}' "$CONTAINER" 2>/dev/null || true)"
fi
if [[ "$current_priority" =~ ^[0-9]+$ ]]; then
  next_priority=$((current_priority + 1))
else
  next_priority=1000
fi

router="principles-${short_sha}"
service="principles-${short_sha}"
redirect="principles-${short_sha}-https-redirect"
release_container="principles-web-next-${short_sha}"
docker rm -f "$release_container" >/dev/null 2>&1 || true
create_app_container "$release_container" \
  --restart unless-stopped \
  --label 'traefik.enable=true' \
  --label 'traefik.docker.network=coolify' \
  --label "principles.deploy.priority=${next_priority}" \
  --label "traefik.http.routers.${router}-http.rule=Host(\`principles.me\`) || Host(\`www.principles.me\`)" \
  --label "traefik.http.routers.${router}-http.entrypoints=http" \
  --label "traefik.http.routers.${router}-http.priority=${next_priority}" \
  --label "traefik.http.routers.${router}-http.middlewares=${redirect}" \
  --label "traefik.http.middlewares.${redirect}.redirectscheme.scheme=https" \
  --label "traefik.http.middlewares.${router}-www-redirect.redirectregex.regex=^https://www\\.principles\\.me/(.*)" \
  --label "traefik.http.middlewares.${router}-www-redirect.redirectregex.replacement=https://principles.me/\${1}" \
  --label "traefik.http.middlewares.${router}-www-redirect.redirectregex.permanent=true" \
  --label "traefik.http.routers.${router}-https.rule=Host(\`principles.me\`) || Host(\`www.principles.me\`)" \
  --label "traefik.http.routers.${router}-https.entrypoints=https" \
  --label "traefik.http.routers.${router}-https.priority=${next_priority}" \
  --label "traefik.http.routers.${router}-https.middlewares=${router}-www-redirect" \
  --label "traefik.http.routers.${router}-https.tls=true" \
  --label "traefik.http.routers.${router}-https.tls.certresolver=letsencrypt" \
  --label "traefik.http.routers.${router}-https.service=${service}" \
  --label "traefik.http.services.${service}.loadbalancer.server.port=3000"

wait_for_health "$release_container" || fail 'Release container did not become healthy.'

running_image_id="$(docker inspect -f '{{.Image}}' "$release_container")"
latest_image_id="$(docker image inspect -f '{{.Id}}' "$IMAGE")"
[ "$running_image_id" = "$latest_image_id" ] || fail 'Release container is not using the image that was just built.'

app_networks=" $(docker inspect -f '{{range $net, $cfg := .NetworkSettings.Networks}}{{$net}} {{end}}' "$release_container") "
case "$app_networks" in *" coolify "*) ;; *) fail 'Release container is missing the coolify network.' ;; esac
case "$app_networks" in *" $DATA_NETWORK "*) ;; *) fail 'Release container is missing the private data network.' ;; esac

# The apex AOP listener resolves the stable Docker name directly. Keep the
# running old container for cached connections and rollback until public verification.
# Use the candidate ID so cleanup can remove it even after its name changes.
release_id="$(docker inspect -f '{{.Id}}' "$release_container")"
release_container="$release_id"
if docker inspect "$CONTAINER" >/dev/null 2>&1; then
  old_backup="principles-web-old-${short_sha}"
  docker rm -f "$old_backup" >/dev/null 2>&1 || true
  docker rename "$CONTAINER" "$old_backup"
fi

docker rename "$release_container" "$CONTAINER"

public_ready=0
for _attempt in $(seq 1 30); do
  public_health="$(curl --fail --silent --show-error --max-time 10 https://principles.me/api/health 2>/dev/null || true)"
  if printf '%s' "$public_health" | grep -Fq '"status":"ok"' && \
     printf '%s' "$public_health" | grep -Fq "\"version\":\"$DEPLOY_SHA\""; then
    public_ready=1
    break
  fi
  sleep 2
done
[ "$public_ready" = '1' ] || fail 'Public origin did not report the healthy release. Restoring the previous container.'

release_container=""

if [ -n "$old_backup" ]; then
  docker rm -f "$old_backup" >/dev/null
  old_backup=""
fi

printf 'DEPLOY_IMAGE_READY=1\n'
printf 'DEPLOY_INTERNAL_HEALTH=1\n'
printf 'DEPLOY_PUBLIC_ROUTE_READY=1\n'
printf 'DEPLOY_ZERO_DOWNTIME_SWAP=1\n'
