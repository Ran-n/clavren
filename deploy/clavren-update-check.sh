#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/09 09:57:45.921632
#+ Revised: 	2026/11/22 00:28:31.474686
# ------------------------------------------------------------------------------

# Checks whether a newer Clavren release is out and writes what it found to
# CLAVREN_DATA_DIR/updates/latest.json, which the dashboard shows. Started by
# clavren-update-check.timer (5 minutes after boot, then every 6 hours) and by
# clavren-update-check.path when the dashboard's Check now writes updates/check-request.
#
# GitHub and GitLab are asked at once and the newer release wins (GitHub on a tie); a source that
# fails is skipped while the other answers. CLAVREN_UPDATE_SOURCE (GitHub's format; Forgejo's
# /api/v1/repos/{owner}/{repo}/releases/latest answers the same way) and
# CLAVREN_UPDATE_SOURCE_GITLAB (GitLab's) point them elsewhere; CLAVREN_UPDATE_SOURCE=off turns
# checking off. A release is installable only when its bundle, .b3 and .minisig are uploaded and
# the signature verifies (clavren-release-verify.sh). A failed check keeps the last good result,
# records why in plain English and exits non-zero, so `systemctl --failed` shows it.
# Needs: curl, jq, openssl, b3sum.
set -euo pipefail
umask 077

here=$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")
# shellcheck source=clavren-release-verify.sh
source "$here/clavren-release-verify.sh"
cd /

bin_dir=/usr/local/bin
release_testing && bin_dir=${CLAVREN_UPDATE_TEST_BIN_DIR:-$bin_dir}
RELEASE_AGENT_VERSION=$("$bin_dir/clavren-admin" --version 2>/dev/null | awk '{ print $NF }') || RELEASE_AGENT_VERSION=''
data_dir=${CLAVREN_DATA_DIR:-/var/lib/clavren}
backup_dir=${CLAVREN_BACKUP_DIR:-/mnt/clavren-backups}
updates_dir=$data_dir/updates
latest=$updates_dir/latest.json

say() { printf 'clavren-update-check: %s\n' "$*"; }
fail() {
    printf 'clavren-update-check: %s\n' "$*" >&2
    exit 1
}

# A check request is answered by this run, whatever its outcome.
rm -f -- "$updates_dir/check-request"

if [[ ${CLAVREN_UPDATE_SOURCE:-} == [Oo][Ff][Ff] ]]; then
    say "checking for updates is off (CLAVREN_UPDATE_SOURCE=off)"
    exit 0
fi

# The same test as backup_drive_mounted in install.sh: the updater needs it to back up first.
if [[ -d $backup_dir && $(stat -c %d "$backup_dir") != "$(stat -c %d /)" ]]; then
    backup_drive_mounted=true
else
    backup_drive_mounted=false
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)

# Writes latest.json in one step: the server sees the whole file or the previous one.
publish() {
    mkdir -p "$updates_dir"
    jq . >"$latest.new"
    mv -f "$latest.new" "$latest"
}

# How each source answered, for the dashboard's status line.
sources_json() {
    local name reason
    for name in github gitlab; do
        reason=$(cat "$work/$name.reason" 2>/dev/null) || reason=''
        jq -n --arg name "$name" --arg reason "$reason" '{name: $name, ok: ($reason == ""), reason: (if $reason == "" then null else $reason end)}'
    done | jq -s .
}

# Keeps the last good release, records why this check failed, and fails the unit.
failed() {
    local reason=$1 previous='{}'
    if [[ -r $latest ]] && jq -e 'type == "object"' "$latest" >/dev/null 2>&1; then
        previous=$(cat "$latest")
    fi
    jq --arg checked_at "$now" --arg error "$reason" --argjson mounted "$backup_drive_mounted" \
        --argjson sources "$(sources_json)" '{
            checked_at: $checked_at,
            version: .version, release_url: .release_url, published_at: .published_at,
            installable: (.installable // false), reason: .reason,
            backup_drive_mounted: $mounted,
            sources: $sources,
            error: $error
        }' <<<"$previous" | publish
    fail "$reason"
}

# Why the release can't be installed, or nothing when it can: its files are all there and its
# signature holds for the version, the bundle's name and the hash in its .b3.
not_installable() {
    local version=$1 bundle_url=$2 checksum_url=$3 signature_url=$4 bundle hash
    [[ $bundle_url != - && $checksum_url != - && $signature_url != - ]] || { printf not_uploaded; return; }
    bundle=$(release_bundle_name "$version")
    if ! { release_fetch_small "$checksum_url" "$work/bundle.b3" && release_fetch_small "$signature_url" "$work/bundle.minisig"; }; then
        printf not_uploaded
        return
    fi
    hash=$(release_checksum "$work/bundle.b3") || { printf unsigned; return; }
    release_verify_statement "$work/bundle.minisig" "$(release_statement "$version" "$bundle" "$hash")" "$work" >"$work/refused" ||
        { say "the $version release is refused: $(cat "$work/refused")" >&2; printf unsigned; }
}

source_name=$(release_pick "$work") || failed "neither GitHub nor GitLab answered ($(release_failures "$work"))"
IFS=$'\t' read -r version page published bundle_url checksum_url signature_url <"$work/$source_name.release"
reason=$(not_installable "$version" "$bundle_url" "$checksum_url" "$signature_url")

jq -n --arg checked_at "$now" --arg version "$version" --arg page "$page" --arg published "$published" \
    --arg reason "$reason" --argjson mounted "$backup_drive_mounted" --argjson sources "$(sources_json)" '{
        checked_at: $checked_at,
        version: $version,
        release_url: (if $page == "-" then null else $page end),
        published_at: (if $published == "-" then null else $published end),
        installable: ($reason == ""),
        reason: (if $reason == "" then null else $reason end),
        backup_drive_mounted: $mounted,
        sources: $sources,
        error: null
    }' | publish

case $reason in
    '') say "the latest release is $version ($(release_source_label "$source_name"))" ;;
    unsigned) say "the latest release is $version; its signature doesn't verify, so it can't be installed" ;;
    *) say "the latest release is $version, not installable yet (its files aren't all uploaded)" ;;
esac
