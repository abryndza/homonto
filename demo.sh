#!/usr/bin/env bash
# Starts homonto against the fake model server with a scripted scenario. No Azure needed.
# Everything the tools do happens in a temporary copy of demo/project, removed on exit.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scenario="$root/crates/fake-responses-api/scenarios/demo.json"
target="${CARGO_TARGET_DIR:-$root/target}"

work=""
server_pid=""

fail() {
    echo "demo.sh: $*" >&2
    exit 1
}

cleanup() {
    trap - EXIT INT TERM
    if [[ -n "$server_pid" ]]; then
        kill "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    if [[ -n "$work" ]]; then
        rm -rf -- "$work"
    fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

command -v cargo >/dev/null || fail "cargo not found: install Rust (stable) first"
[[ -f "$scenario" ]] || fail "missing scenario file $scenario"

echo "Building homonto and fake-responses-api…"
(cd "$root" && cargo build --workspace --quiet) || fail "the build failed, see the errors above"
server="$target/debug/fake-responses-api"
homonto="$target/debug/homonto"
[[ -x "$server" ]] || fail "no $server after the build"
[[ -x "$homonto" ]] || fail "no $homonto after the build"

work="$(mktemp -d "${TMPDIR:-/tmp}/homonto-demo.XXXXXX")"
cp -R "$root/demo/project" "$work/project"

log="$work/server.log"
"$server" --scenario "$scenario" --loop --port 0 >/dev/null 2>"$log" &
server_pid=$!

endpoint=""
for _ in $(seq 100); do
    kill -0 "$server_pid" 2>/dev/null || fail "the server stopped at start:
$(cat "$log")"
    endpoint="$(sed -n 's/^listening on //p' "$log" | head -n1)"
    [[ -n "$endpoint" ]] && break
    sleep 0.1
done
[[ -n "$endpoint" ]] || fail "the server did not report its address in 10 s:
$(cat "$log")"

cat <<EOT

Server: $endpoint (scenario: demo.json)
Working folder: $work/project

Type any message and press Enter. Questions: Enter = yes, Esc = no.
Another message after the last answer starts the tour again. Ctrl+C quits.
EOT
sleep 1

cd "$work/project"
status=0
AZURE_OPENAI_ENDPOINT="$endpoint" AZURE_OPENAI_KEY="fake-key" "$homonto" || status=$?
exit "$status"
