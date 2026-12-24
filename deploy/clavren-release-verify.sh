#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/22 00:10:52.996744
#+ Revised: 	2026/11/22 00:28:28.553803
# ------------------------------------------------------------------------------

# Sourced by clavren-update-check.sh and clavren-update.sh: where releases come from, the limits
# on every download, and the check of a release's signature. One copy, so the unprivileged check
# and the root updater can't disagree.
#
# A release is offered only when its bundle, the bundle's .b3 and its .minisig are uploaded and
# the .minisig verifies against one of the release keys below. The .minisig is in minisign's
# format (anyone can check a bundle with: minisign -Vm <bundle> -P <key>); its trusted comment is
#   clavren-release-v2 version:<version> file:<bundle> blake3:<hash>
# so a genuine older bundle can't be served as the offered one. Checked with openssl (3.0 or
# newer, for Ed25519 with -rawin) and b3sum, before the bundle is downloaded and again after.
# Needs: curl, jq, openssl, b3sum, base64, cmp, sort.

# The release keys in minisign's form, signing key first, then the backup kept offline. The same
# two as `clavren-sign keys` and the README (tests compare them).
readonly CLAVREN_RELEASE_KEYS=(
    RWSeVHL0kmMcts798vEs53odT4r0t8PStLiezJ3lbhlFmm273RvGtmi3
    RWQZWnsyFgMHJY/onaEvFdvCwjlp1KohVYTZfyO+azx0V714QH/fJLj4
)
readonly RELEASE_GITHUB=https://api.github.com/repos/Ran-n/clavren/releases/latest
readonly RELEASE_GITLAB=https://gitlab.com/api/v4/projects/Ran-n%2Fclavren/releases/permalink/latest
readonly RELEASE_ANSWER_LIMIT=1048576
readonly RELEASE_SMALL_LIMIT=1024
# shellcheck disable=SC2034 # used by clavren-update.sh, which sources this file
readonly RELEASE_BUNDLE_LIMIT=67108864
readonly RELEASE_TARGET=aarch64-linux

# CLAVREN_UPDATE_TEST=1 is for the script tests (crates/clavren-server/tests/update_scripts.rs)
# only: it allows plain http:// sources, trusts the keys in CLAVREN_UPDATE_TEST_KEYS instead of
# the release keys, and shortens the time limits to CLAVREN_UPDATE_TEST_TIMEOUT seconds. Only
# root and the unit files set the scripts' environment, so it opens nothing to the server.
release_testing() { [[ ${CLAVREN_UPDATE_TEST:-} == 1 ]]; }

release_keys() {
    if release_testing && [[ -n ${CLAVREN_UPDATE_TEST_KEYS:-} ]]; then
        # shellcheck disable=SC2086 # split on purpose: the test keys are a space-separated list
        printf '%s\n' $CLAVREN_UPDATE_TEST_KEYS
    else
        printf '%s\n' "${CLAVREN_RELEASE_KEYS[@]}"
    fi
}

release_bundle_name() { printf 'clavren-%s-%s.tar.gz' "$1" "$RELEASE_TARGET"; }

release_statement() { printf 'clavren-release-v2 version:%s file:%s blake3:%s' "$1" "$2" "${3,,}"; }

# curl with the limits every request has: https only, 10 s to connect, 30 s in all, and only
# the URL, Accept and User-Agent: Clavren/<version> sent. $1 is the size cap in bytes.
release_curl() {
    local cap=$1 total=30 connect=10
    shift
    local protocol=(--proto '=https' --proto-redir '=https')
    if release_testing; then
        protocol=(--proto '=http,https' --proto-redir '=http,https')
        total=${CLAVREN_UPDATE_TEST_TIMEOUT:-$total}
        connect=$total
    fi
    curl -fsS -L --max-redirs 5 "${protocol[@]}" --connect-timeout "$connect" --max-time "$total" \
        --max-filesize "$cap" -H "User-Agent: Clavren/${RELEASE_AGENT_VERSION:-unknown}" "$@"
}

# A plain sentence for a curl exit code, without the URL.
release_curl_reason() {
    case $1 in
        6) printf "the server couldn't be found" ;;
        7) printf 'the connection failed' ;;
        22) printf 'the server answered %s' "${2:-with an error}" ;;
        28) printf 'the request timed out' ;;
        35 | 51 | 58 | 60) printf 'the secure connection failed' ;;
        1) printf "the server didn't use HTTPS" ;;
        63) printf 'the answer was too large' ;;
        *) printf 'the request failed (curl error %s)' "$1" ;;
    esac
}

release_source_url() {
    case $1 in
        github) printf '%s' "${CLAVREN_UPDATE_SOURCE:-$RELEASE_GITHUB}" ;;
        gitlab) printf '%s' "${CLAVREN_UPDATE_SOURCE_GITLAB:-$RELEASE_GITLAB}" ;;
    esac
}

release_source_label() { [[ $1 == github ]] && printf GitHub || printf GitLab; }

# Asks one forge for its latest release. Writes <dir>/<name>.release (one line, tab-separated:
# version, page, published, bundle URL, .b3 URL, .minisig URL; a missing file is "-") or
# <dir>/<name>.reason (why it can't be used). Never fails: the caller decides with both.
release_fetch_latest() {
    local name=$1 dir=$2 url accept code=0 status
    url=$(release_source_url "$name")
    if [[ ! $url =~ ^https://[^[:space:]]+$ ]] && ! { release_testing && [[ $url =~ ^http://[^[:space:]]+$ ]]; }; then
        printf 'the address %s is not https://' "$url" >"$dir/$name.reason"
        return 0
    fi
    accept=$([[ $name == github ]] && printf 'application/vnd.github+json' || printf 'application/json')
    status=$(release_curl "$RELEASE_ANSWER_LIMIT" -H "Accept: $accept" -o "$dir/$name.json" -w '%{http_code}' \
        "$url" 2>/dev/null) || code=$?
    if ((code != 0)); then
        release_curl_reason "$code" "$status" >"$dir/$name.reason"
        return 0
    fi
    release_parse "$name" "$dir/$name.json" >"$dir/$name.release" 2>/dev/null ||
        { rm -f -- "$dir/$name.release"; printf "the answer is not a release" >"$dir/$name.reason"; }
}

# The release line from a forge's JSON, or failure. Drafts and pre-releases are skipped (their
# tags aren't vX.Y.Z either).
release_parse() {
    local testing=false
    release_testing && testing=true
    jq -er --arg forge "$1" --arg target "$RELEASE_TARGET" --argjson testing "$testing" '
        def address($scheme): if type == "string" and test("^" + $scheme + "://[^\\s\"]+$") then . else null end;
        def https: address("https");
        def download: address(if $testing then "https?" else "https" end);
        def files: if $forge == "github"
            then [(.assets // [])[] | {name, url: .browser_download_url}]
            else [(.assets.links // [])[] | {name, url: (.direct_asset_url // .url)}] end;
        def url_of($name): ([files[] | select(.name == $name) | .url | download] | first) // "-";
        select(type == "object" and (.tag_name | type) == "string")
        | select((.draft // false) == false and (.prerelease // false) == false and (.upcoming_release // false) == false)
        | (.tag_name | ltrimstr("v")) as $version
        | select($version | test("^(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)$"))
        | ("clavren-" + $version + "-" + $target + ".tar.gz") as $bundle
        | [ $version,
            ((if $forge == "github" then .html_url else ._links.self end) | https) // "-",
            ((if $forge == "github" then .published_at else .released_at end) | strings) // "-",
            url_of($bundle), url_of($bundle + ".b3"), url_of($bundle + ".minisig") ]
        | @tsv' "$2"
}

# Asks GitHub and GitLab at once, then prints the name of the source with the newest release
# (GitHub on a tie). Fails when neither answered; the reasons stay in <dir>/<name>.reason.
release_pick() {
    local dir=$1 name best='' best_version=''
    release_fetch_latest github "$dir" &
    release_fetch_latest gitlab "$dir" &
    wait
    for name in github gitlab; do
        [[ -s $dir/$name.release ]] || continue
        local version
        version=$(cut -f1 "$dir/$name.release")
        if [[ -z $best || ($version != "$best_version" && $(printf '%s\n%s\n' "$best_version" "$version" | sort -V | tail -n 1) == "$version") ]]; then
            best=$name best_version=$version
        fi
    done
    [[ -n $best ]] || return 1
    printf '%s' "$best"
}

# "GitHub: the request timed out; GitLab: the server answered 503" for the sources that failed.
release_failures() {
    local dir=$1 name out=()
    for name in github gitlab; do
        [[ -s $dir/$name.reason ]] && out+=("$(release_source_label "$name"): $(cat "$dir/$name.reason")")
    done
    local IFS=';'
    printf '%s' "${out[*]}" | sed 's/;/; /g'
}

# Downloads a .b3 or .minisig (1 KiB at most) to $2.
release_fetch_small() { release_curl "$RELEASE_SMALL_LIMIT" -o "$2" "$1" 2>/dev/null; }

# The hash of a .b3 file: the first 64 characters of its first line, which must be hex.
release_checksum() {
    local line
    IFS= read -r line <"$1" || [[ -n $line ]] || return 1
    line=${line:0:64}
    [[ $line =~ ^[0-9a-fA-F]{64}$ ]] || return 1
    printf '%s' "${line,,}"
}

# Checks <sig> before anything is downloaded: its second signature is by a release key, and its
# trusted comment is exactly <expected>. Leaves in <dir> the first signature (file.sig) and the
# signing key (key.pem) for release_verify_file. On failure prints the reason and returns 1.
release_verify_statement() {
    local sig=$1 expected=$2 dir=$3 l1='' l2='' l3='' l4='' comment key
    { IFS= read -r l1; IFS= read -r l2; IFS= read -r l3; IFS= read -r l4 || [[ -n $l4 ]]; } <"$sig" ||
        { printf 'the signature file is incomplete'; return 1; }
    l1=${l1%$'\r'} l2=${l2%$'\r'} l3=${l3%$'\r'} l4=${l4%$'\r'}
    [[ $l1 == 'untrusted comment:'* && $l3 == 'trusted comment: '* ]] ||
        { printf "the signature file isn't in minisign's format"; return 1; }
    comment=${l3#trusted comment: }
    if ! { base64 -d <<<"$l2" >"$dir/first.bin" 2>/dev/null && base64 -d <<<"$l4" >"$dir/global.sig" 2>/dev/null; }; then
        printf "the signature file isn't in minisign's format"
        return 1
    fi
    [[ $(wc -c <"$dir/first.bin") -eq 74 && $(head -c 2 "$dir/first.bin") == ED && $(wc -c <"$dir/global.sig") -eq 64 ]] ||
        { printf "the signature isn't a prehashed minisign signature"; return 1; }
    tail -c 64 "$dir/first.bin" >"$dir/file.sig"
    head -c 10 "$dir/first.bin" | tail -c 8 >"$dir/id.bin"
    { cat "$dir/file.sig"; printf '%s' "$comment"; } >"$dir/global.msg"
    while IFS= read -r key; do
        release_key_pem "$key" "$dir" || continue
        cmp -s "$dir/id.bin" "$dir/key.id" || continue
        if openssl pkeyutl -verify -pubin -inkey "$dir/key.pem" -rawin -in "$dir/global.msg" \
            -sigfile "$dir/global.sig" >/dev/null 2>&1; then
            [[ $comment == "$expected" ]] && return 0
            printf 'the signature is for "%s", not "%s"' "$comment" "$expected"
            return 1
        fi
    done < <(release_keys)
    printf "the release isn't signed with a Clavren release key"
    return 1
}

# Checks the downloaded <file> against the first signature release_verify_statement accepted.
release_verify_file() {
    local file=$1 dir=$2
    openssl dgst -blake2b512 -binary "$file" >"$dir/file.b2" &&
        openssl pkeyutl -verify -pubin -inkey "$dir/key.pem" -rawin -in "$dir/file.b2" -sigfile "$dir/file.sig" >/dev/null 2>&1
}

# A minisign public key as a PEM file (<dir>/key.pem) and its key ID (<dir>/key.id).
release_key_pem() {
    local key=$1 dir=$2
    base64 -d <<<"$key" >"$dir/key.bin" 2>/dev/null || return 1
    [[ $(wc -c <"$dir/key.bin") -eq 42 && $(head -c 2 "$dir/key.bin") == Ed ]] || return 1
    head -c 10 "$dir/key.bin" | tail -c 8 >"$dir/key.id"
    {
        printf -- '-----BEGIN PUBLIC KEY-----\n'
        { printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; tail -c 32 "$dir/key.bin"; } | base64 -w0
        printf '\n-----END PUBLIC KEY-----\n'
    } >"$dir/key.pem"
}
