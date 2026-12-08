#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
: "${RESTIC_PASSWORD_FILE:?Set RESTIC_PASSWORD_FILE to an authorized recovery key file}"
export RESTIC_REPOSITORY="${RESTIC_REPOSITORY:-rclone:backup_drive:PRINCIPLES_PRIVATE_BACKUPS/postgres}"
export RCLONE_CONFIG="${RCLONE_CONFIG:-/etc/principles-backup/rclone.conf}"
export RESTIC_PASSWORD_FILE

snapshot="$(restic snapshots --json --host principles-production --tag postgres --latest 1 | python3 -c '
import json, sys
snapshot, = json.load(sys.stdin)
print(snapshot["id"])
')"
[[ "$snapshot" =~ ^[0-9a-f]{64}$ ]]

started=$SECONDS
container="$(docker run --rm --detach --network none --shm-size 64m \
    --tmpfs /var/lib/postgresql/data:rw,nosuid,nodev,mode=0700,size=512m \
    -e POSTGRES_HOST_AUTH_METHOD=trust postgres:16-bookworm)"
trap 'docker stop --time 2 "$container" >/dev/null' EXIT

ready=0
for ((attempt = 0; attempt < 60; attempt++)); do
    if docker exec "$container" pg_isready -h 127.0.0.1 -U postgres >/dev/null 2>&1; then
        ready=1
        break
    fi
    sleep 1
done
(( ready == 1 ))
docker exec "$container" createdb -U postgres --template template0 recovery
restic dump "$snapshot" /postgres.dump |
    docker exec --interactive "$container" pg_restore -U postgres -d recovery \
        --exit-on-error --no-owner --no-privileges

docker exec "$container" psql -XAt -v ON_ERROR_STOP=1 -U postgres -d recovery -c '
SELECT count(*) FROM public.schema_migrations HAVING count(*) > 0;
SELECT to_regclass($name$public.workspaces$name$) IS NOT NULL;
' | python3 -c '
import sys
migrations, workspace_table = sys.stdin.read().splitlines()
assert int(migrations) > 0 and workspace_table == "t"
print(f"RESTORE_SCHEMA_OK migrations={migrations}")
'
printf 'RECOVERY_SNAPSHOT=%s RESTORE_SECONDS=%s\n' "${snapshot:0:12}" "$((SECONDS - started))"
