#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/09 09:57:46.001976
#+ Revised: 	2026/12/29 00:48:09.427717
# ------------------------------------------------------------------------------

# Installs a newer Clavren release when the dashboard asks for one. Runs as root, started by
# clavren-update.path when the server writes CLAVREN_DATA_DIR/updates/request.json.
#
# The request comes from the unprivileged server, so it is untrusted: it may only name a version
# (three plain numbers) and whether to skip the backup (true or false), and it is checked before
# anything uses it. Everything else is decided here: the version must be the newest release
# GitHub or GitLab reports right now and newer than the installed one; its signature must verify
# (clavren-release-verify.sh) before the bundle is requested; the bundle must then match the
# signed BLAKE3 hash and the signature, and its own deploy/install.sh does the upgrade (backup
# first, old binaries kept as *.previous, restart), exactly as an upgrade by hand. Nothing the
# check script wrote is trusted.
#
# Progress goes to CLAVREN_UPDATE_STATUS (default /var/lib/clavren-update/status.json, in a folder
# only root writes; the server reads it), and every line to the journal: journalctl -u clavren-update.
# Needs: curl, jq, openssl, b3sum, tar, flock.
set -Eeuo pipefail
umask 022

here=$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")
# shellcheck source=clavren-release-verify.sh
source "$here/clavren-release-verify.sh"
cd /

BIN_DIR=/usr/local/bin
release_testing && BIN_DIR=${CLAVREN_UPDATE_TEST_BIN_DIR:-$BIN_DIR}
readonly BIN_DIR
# The server reads the same variable (CLAVREN_UPDATE_STATUS); its folder is root's alone.
readonly STATUS_FILE=${CLAVREN_UPDATE_STATUS:-/var/lib/clavren-update/status.json}
readonly STATUS_DIR=${STATUS_FILE%/*}
readonly LOCK=$STATUS_DIR/update.lock
readonly MIN_FREE_KB=$((200 * 1024))
readonly WORK_PARENT=/var/tmp
readonly BUNDLE_SECONDS=300

# What the steps share. The download folder is removed on exit, however the script ends.
work='' version='' stage=starting started_at='' skip='' installed=''
data_dir=${CLAVREN_DATA_DIR:-/var/lib/clavren}
updates_dir=$data_dir/updates
bundle='' bundle_url='' checksum_url='' signature_url='' signed_hash=''
trap '[[ -z $work ]] || rm -rf -- "$work"' EXIT

say() { printf 'clavren-update: %s\n' "$*"; }

# Bash reads a script as it runs, and install.sh replaces this file: every function is defined
# before main starts, and main is the last thing read. One file on purpose (it is copied and run
# alone), but each step is its own function with its own failure message.
main() {
    started_at=$(now)
    # Any failure not handled below still ends as "failed", never as an update stuck "running".
    trap 'unexpected $LINENO' ERR
    take_lock
    read_request
    check_machine
    find_release
    verify_release
    fetch_bundle
    unpack_bundle
    run_installer
    report
}

# One update at a time. systemd never runs the service twice at once; the lock covers a run
# started by hand. The folder belongs to the clavren user: refuse a link, then work inside it by
# relative names. Nothing in it is touched before this, a request dropped because an update is
# running included: root must never delete through a link the clavren user put there.
take_lock() {
    install -d -m 0755 "$STATUS_DIR"
    exec 9>"$LOCK"
    local busy=0
    flock -n 9 || busy=1
    if [[ ! -d $updates_dir || -L $updates_dir ]] || ! cd -P -- "$updates_dir" || [[ $(pwd -P) != "$updates_dir" ]]; then
        ((busy)) && { say "another update is running, and $updates_dir is not a plain folder"; exit 1; }
        refuse "$updates_dir is not a folder where it should be."
    fi
    if ((busy)); then
        say "another update is running; this request is dropped"
        rm -f -- request.json
        exit 1
    fi
}

read_request() {
    if [[ ! -e request.json ]]; then
        say "there is no update request; nothing to do"
        exit 0
    fi
    [[ -f request.json && ! -L request.json ]] || refuse "The update request is not a plain file."
    # Taken: the path unit doesn't fire again, and the server sees no pending request.
    mv -f -- request.json request.taken
    local request requested
    request=$(head -c 1024 request.taken)
    rm -f -- request.taken
    requested=$(jq -r 'if type == "object" and (keys - ["skip_backup", "version"]) == [] and (.version | type) == "string" then .version else "" end' <<<"$request" 2>/dev/null) ||
        refuse "The update request is not valid."
    [[ $requested =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || refuse "The update request names no valid version."
    version=$requested
    skip=$(jq -r 'if (.skip_backup | type) == "boolean" then .skip_backup else "" end' <<<"$request")
    [[ $skip == true || $skip == false ]] || refuse "The update request doesn't say whether to back up."
    status running "$stage"
    say "updating to $version$([[ $skip == true ]] && printf ' without a backup')"
}

check_machine() {
    if ! release_testing; then
        [[ $(uname -m) == aarch64 ]] || refuse "Releases are built for 64-bit Raspberry Pi OS (aarch64); this machine is $(uname -m)."
    fi
    # The last word: "Clavren 0.8.0" now, "clavren-admin 0.7.0" from releases before 0.8.
    installed=$("$BIN_DIR/clavren-admin" --version 2>/dev/null | awk '{ print $NF }') || installed=''
    [[ -n $installed ]] || refuse "The installed version can't be read ($BIN_DIR/clavren-admin --version failed)."
    RELEASE_AGENT_VERSION=$installed
    if [[ $installed == "$version" || $(printf '%s\n%s\n' "$installed" "$version" | sort -V | tail -n 1) != "$version" ]]; then
        refuse "$version is not newer than the installed $installed."
    fi
    local free_kb
    free_kb=$(df -Pk "$WORK_PARENT" | awk 'NR == 2 { print $4 }')
    ((free_kb >= MIN_FREE_KB)) || refuse "Less than 200 MB is free in $WORK_PARENT; free some space and try again."
}

# Asks GitHub and GitLab again rather than trust anything the server wrote.
find_release() {
    stage=downloading
    status running "$stage"
    work=$(mktemp -d "$WORK_PARENT/clavren-update.XXXXXX")
    local source_name newest
    source_name=$(release_pick "$work") ||
        refuse "The release list could not be fetched ($(release_failures "$work")); try again later."
    # the release page and its date are for the dashboard; installing needs only the files
    IFS=$'\t' read -r newest _ _ bundle_url checksum_url signature_url <"$work/$source_name.release"
    [[ $newest == "$version" ]] || refuse "$version is no longer the newest release; reload the page to see the current one."
    [[ $bundle_url != - ]] || refuse "The $version release has no bundle yet; try again once it is uploaded."
    [[ $checksum_url != - && $signature_url != - ]] ||
        refuse "The $version release has no checksum or signature yet; try again once they are uploaded."
    bundle=$(release_bundle_name "$version")
    say "found $version on $(release_source_label "$source_name")"
}

# Before one byte of the bundle is asked for: the signed statement names this version, this
# bundle and the hash in its .b3.
verify_release() {
    release_fetch_small "$checksum_url" "$work/$bundle.b3" || refuse "The checksum download failed; nothing was installed."
    release_fetch_small "$signature_url" "$work/$bundle.minisig" || refuse "The signature download failed; nothing was installed."
    signed_hash=$(release_checksum "$work/$bundle.b3") || refuse "The checksum file is not for $bundle, so nothing was installed."
    local name='' reason
    read -r _ name <"$work/$bundle.b3" || true
    [[ $name == "$bundle" ]] || refuse "The checksum file is not for $bundle, so nothing was installed."
    reason=$(release_verify_statement "$work/$bundle.minisig" "$(release_statement "$version" "$bundle" "$signed_hash")" "$work") ||
        refuse "The $version release isn't signed with Clavren's release key ($reason), so nothing was installed."
}

fetch_bundle() {
    local total=$BUNDLE_SECONDS
    release_testing && total=${CLAVREN_UPDATE_TEST_TIMEOUT:-$total}
    release_curl "$RELEASE_BUNDLE_LIMIT" --max-time "$total" -o "$work/$bundle" "$bundle_url" ||
        refuse "The download of $version failed; nothing was installed."
}

unpack_bundle() {
    stage=checking
    status running "$stage"
    local hash
    hash=$(b3sum --no-names "$work/$bundle") || refuse "The download couldn't be hashed; nothing was installed."
    [[ ${hash,,} == "$signed_hash" ]] || refuse "The download didn't match its checksum, so nothing was installed."
    release_verify_file "$work/$bundle" "$work" ||
        refuse "The download isn't the file Clavren's release key signed, so nothing was installed."
    tar -xzf "$work/$bundle" -C "$work" || refuse "The bundle could not be unpacked; nothing was installed."
    [[ -f $work/clavren-$version-$RELEASE_TARGET/deploy/install.sh ]] || refuse "The bundle has no deploy/install.sh; nothing was installed."
}

run_installer() {
    stage=$([[ $skip == true ]] && printf installing || printf backing_up)
    status running "$stage"
    local args=() result reached backup='the backup made before the update'
    [[ $skip == true ]] && backup='your last backup (none was made before this update)'
    [[ $skip == true ]] && args+=(--skip-backup)
    trap - ERR
    set +e
    bash "$work/clavren-$version-$RELEASE_TARGET/deploy/install.sh" "${args[@]}" </dev/null 2>&1 | follow
    result=${PIPESTATUS[0]}
    set -e
    trap 'unexpected $LINENO' ERR
    # How far install.sh got, by the lines it printed (none: it stopped in its own checks).
    reached=$(cat "$work/stage" 2>/dev/null) || reached=''
    stage=${reached:-$stage}
    ((result == 0)) && return 0
    case $reached in
        backing_up) refuse "The backup before the update failed, so nothing was installed; see journalctl -u clavren-backup." ;;
        installing | restarting)
            refuse "The update stopped after the new files were copied. Go back to the previous version (deployment.md, Going back): sudo systemctl stop clavren && sudo cp -p $BIN_DIR/clavren.previous $BIN_DIR/clavren && sudo cp -p $BIN_DIR/clavren-admin.previous $BIN_DIR/clavren-admin && sudo systemctl start clavren. If it doesn't start then, the update had already changed the database: restore $backup too, with sudo $here/clavren-restore.sh ARCHIVE." ;;
        *) refuse "The installer stopped before changing anything; see journalctl -u clavren-update." ;;
    esac
}

report() {
    status succeeded "$stage" '' "$(now)"
    say "updated to $version"
}

now() { date -u +%Y-%m-%dT%H:%M:%SZ; }

# Writes status.json in one step, in root's own folder. Each step is checked by hand: refuse calls
# this where set -e is off, and on a full disk an empty file would replace the last good one.
status() {
    local state=$1 at_stage=$2 message=${3:-} finished=${4:-}
    local temporary
    temporary=$(mktemp "$STATUS_DIR/.status.XXXXXX") || return 1
    if ! jq -n --arg version "$version" --arg state "$state" --arg stage "$at_stage" --arg message "$message" \
        --arg started_at "$started_at" --arg finished_at "$finished" '{
            version: (if $version == "" then null else $version end),
            state: $state,
            stage: $stage,
            message: (if $message == "" then null else $message end),
            started_at: $started_at,
            finished_at: (if $finished_at == "" then null else $finished_at end)
        }' >"$temporary" || ! chmod 0644 "$temporary" || ! mv -f -- "$temporary" "$STATUS_FILE"; then
        rm -f -- "$temporary"
        return 1
    fi
}

# Records why the update can't go on, for the dashboard and the journal, and stops.
refuse() {
    trap - ERR
    say "$1" >&2
    status failed "$stage" "$1" "$(now)" || say "the status file could not be written either" >&2
    exit 1
}

# shellcheck disable=SC2329 # called by the ERR trap
unexpected() {
    # In a $(…) the outer command fails too and reports it; one report is enough.
    ((BASH_SUBSHELL == 0)) || exit 1
    refuse "The update stopped unexpectedly at the $stage step (clavren-update.sh line $1); see journalctl -u clavren-update."
}

# Passes install.sh's lines to the journal and follows its stages.
follow() {
    local line
    while IFS= read -r line; do
        printf '%s\n' "$line"
        case $line in
            *"backing up before the upgrade"*) stage=backing_up ;;
            *"installing files"*) stage=installing ;;
            *"starting clavren"*) stage=restarting ;;
            *) continue ;;
        esac
        printf '%s' "$stage" >"$work/stage"
        status running "$stage"
    done
}

main "$@"; exit
