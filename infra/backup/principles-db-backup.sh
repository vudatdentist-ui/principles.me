#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

cd /run/principles-db-backup
exec 9>backup.lock
flock -n 9
trap 'rm -f -- postgres.dump' EXIT
docker exec --user postgres principles-postgres sh -ec '
    exec pg_dump --username="$POSTGRES_USER" --dbname="$POSTGRES_DB" --format=custom
' > postgres.dump
test -s postgres.dump
docker exec --interactive --user postgres principles-postgres pg_restore --list < postgres.dump >/dev/null

restic backup --host principles-production --tag postgres postgres.dump
