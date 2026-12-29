#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/03 05:07:51.919967
#+ Revised: 	2026/12/29 01:12:15.624028
# ------------------------------------------------------------------------------

# Restores a Clavren backup made by clavren-backup.sh onto this machine: checks the BLAKE3
# checksum, decrypts it if it is an age archive, stops Clavren, replaces the database contents and
# master.key, and starts Clavren again. Run as root; see docs/backup-and-recovery.md.
#   clavren-restore.sh /mnt/clavren-backups/clavren-20270115T031502Z.tar
#   clavren-restore.sh archive.tar.age ~/age-identity.txt
# To go back to an older Clavren, put its programs back first: the newer ones would change the
# restored database again as soon as they start.
set -euo pipefail
umask 077

stopped=false
fail() {
    stopped=false # the message says how things were left
    printf 'clavren-restore: %s\n' "$*" >&2
    exit 1
}

# Replaces everything in schema public of database $2 with dump $1, or changes nothing. pg_restore
# --clean isn't enough: it only drops what the dump knows, so a newer version's tables stop it.
# The schema itself stays: made again, it would have another owner and no rights for others, and
# later dumps would carry that. COMMIT is sent only once pg_restore has written the whole dump:
# psql rolls back when its input ends without it, while its --single-transaction would commit half.
restore_database() {
    local dump=$1 url=$2
    {
        cat <<'SQL'
BEGIN;
SET client_min_messages = warning;
DO $$
DECLARE
    statements text[];
    statement text;
BEGIN
    -- Listed whole before the first drop: CASCADE takes later ones along, hence IF EXISTS.
    -- Tables first: their own sequences can't be dropped alone. Extensions stay, with what is theirs.
    SELECT array_agg(format('DROP %s IF EXISTS %s CASCADE', replace(object.type, 'composite ', ''), object.identity)
                     ORDER BY object.type <> 'table')
      INTO statements
      FROM pg_depend AS member
     CROSS JOIN LATERAL pg_identify_object(member.classid, member.objid, 0) AS object
     WHERE member.refclassid = 'pg_namespace'::regclass AND member.refobjid = 'public'::regnamespace
       AND member.deptype = 'n' AND member.classid <> 'pg_extension'::regclass
       AND NOT EXISTS (SELECT FROM pg_depend AS owned
                        WHERE owned.classid = member.classid AND owned.objid = member.objid AND owned.deptype = 'e');
    FOREACH statement IN ARRAY coalesce(statements, '{}') LOOP
        EXECUTE statement;
    END LOOP;
END
$$;
SQL
        pg_restore --no-owner --exit-on-error --file=- "$dump" && printf 'COMMIT;\n'
    } | psql --dbname="$url" --quiet --no-psqlrc -v ON_ERROR_STOP=1 >/dev/null
}

[[ $EUID -eq 0 ]] || fail "run as root (it stops the service and writes /var/lib/clavren)"
archive=${1:?usage: clavren-restore.sh ARCHIVE [AGE_IDENTITY_FILE]}
identity=${2:-}
env_file=${CLAVREN_ENV_FILE:-/etc/clavren/clavren.env}
[[ -f $archive ]] || fail "$archive not found"
[[ -f $archive.b3 ]] || fail "$archive.b3 (its checksum) not found"

# shellcheck source=clavren.env.example
set -a && . "$env_file" && set +a
database_url=${CLAVREN_DATABASE_URL:?CLAVREN_DATABASE_URL is not set in $env_file}
data_dir=${CLAVREN_DATA_DIR:-/var/lib/clavren}

(cd "$(dirname "$archive")" && b3sum --check --quiet "$(basename "$archive").b3") || fail "checksum mismatch: the archive is damaged"

work=$(mktemp -d)
new_key=$data_dir/master.key.restoring
finish() {
    rm -rf "$work" "$new_key"
    if $stopped; then
        printf 'clavren-restore: interrupted, and Clavren is stopped: run this again\n' >&2
    fi
}
trap finish EXIT
tar_file=$archive
if [[ $archive == *.age ]]; then
    [[ -n $identity ]] || fail "$archive is encrypted: pass the age identity file as the second argument"
    age --decrypt --identity "$identity" --output "$work/backup.tar" "$archive"
    tar_file=$work/backup.tar
fi
tar -C "$work" -xf "$tar_file" clavren.dump master.key

# On the data disk before anything stops: once the database is restored, only a rename is left to do.
install -d -o clavren -g clavren -m 0700 "$data_dir"
install -o clavren -g clavren -m 0600 "$work/master.key" "$new_key"

systemctl stop clavren
stopped=true
# One transaction: a failed restore leaves the database as it was, so Clavren can start again on it.
if ! restore_database "$work/clavren.dump" "$database_url"; then
    systemctl start clavren || fail "the restore failed (see above); nothing was changed, but Clavren didn't start again"
    fail "the restore failed (see above); nothing was changed and Clavren was started again"
fi
mv -f "$new_key" "$data_dir/master.key" ||
    fail "the database was restored but its master.key was not put in $data_dir, so Clavren stays stopped: run this again"
systemctl start clavren || fail "the backup was restored, but Clavren didn't start: see \`journalctl -u clavren\`"
stopped=false

# shellcheck disable=SC2016 # the backquotes are shown, not run
printf 'clavren-restore: restored %s; check `systemctl status clavren` and the Overview\n' "$(basename "$archive")"
