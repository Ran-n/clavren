#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/11/09 08:54:53.971947
#+ Revised: 	2026/12/24 11:26:09.565437
# ------------------------------------------------------------------------------

# The checks to run before every push to main, which GitHub also runs for pull requests
# (docs/development.md).
# Needs DATABASE_URL pointing at a PostgreSQL 17 server where that user may create databases.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

: "${DATABASE_URL:?DATABASE_URL must point at a PostgreSQL 17 server}"

# pg_dump must match the server's version. Where another PostgreSQL is installed too (GitHub's
# image has 16), the plain `pg_dump` is that one's: put the 17 client first. On Windows (Git Bash)
# the installer's folder is the place; the Linux folder is missing there, so the loop skips it.
for pg17_bin in /usr/lib/postgresql/17/bin "/c/Program Files/PostgreSQL/17/bin"; do
    if [[ -d $pg17_bin ]]; then
        PATH=$pg17_bin:$PATH
        break
    fi
done
pg_dump_version=$(pg_dump --version)
case $pg_dump_version in
    "pg_dump (PostgreSQL) 17."*) ;;
    *) echo "ci.sh: needs the PostgreSQL 17 client programs, found: $pg_dump_version" >&2; exit 1 ;;
esac

# the dashboard first: the server embeds web/admin/dist, and its tests check the files
(cd web/admin && npm ci && npm run typecheck && npm run build)
cargo fmt --check
# the docs: every relative link and anchor resolves, and the changelog keeps its format
cargo xtask check-links
cargo xtask check-changelog
# known vulnerabilities in Cargo.lock (accepted ones, with the reason, in .cargo/audit.toml)
cargo audit
cargo clippy --all-targets -- -D warnings
cargo test --workspace
