#!/usr/bin/env bash
# pruf vs promptfoo hyperfine benchmark harness (M4-T4).
#
# Compares cold startup latency, 100-case mock-eval throughput (--no-cache -j 16)
# and peak RSS between the release `pruf` binary and Node.js `promptfoo`,
# both pointed at a loopback-only OpenAI-compatible mock server (python3 stdlib).
#
# Safety: no real network (loopback 127.0.0.1 only, NO_PROXY enforced), no real
# credentials (an ephemeral random fake key is exported as OPENAI_API_KEY),
# promptfoo telemetry and update checks are disabled, and all subprocesses /
# temp files are cleaned up via trap.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
PRUF_BIN="${ROOT_DIR}/target/release/pruf"
RUNS=5

log() { printf '[bench-hyperfine] %s\n' "$*"; }
die() { printf '[bench-hyperfine] ERROR: %s\n' "$*" >&2; exit 1; }

# ---------------------------------------------------------------------------
# 1. Prerequisites (report only — never install, never run benchmark if missing)
# ---------------------------------------------------------------------------
missing=()
for tool in hyperfine promptfoo python3; do
  if ! command -v "${tool}" >/dev/null 2>&1; then
    missing+=("${tool}")
  fi
done
if [[ ! -x /usr/bin/time ]]; then
  missing+=("/usr/bin/time")
fi
if [[ "${#missing[@]}" -gt 0 ]]; then
  printf '[bench-hyperfine] Missing required tools: %s\n' "${missing[*]}" >&2
  printf '[bench-hyperfine] Install them manually, then re-run this script.\n' >&2
  exit 1
fi
if [[ ! -x "${PRUF_BIN}" ]]; then
  die "release binary not found at ${PRUF_BIN}; run: cargo build --release"
fi

OS="$(uname -s)"
case "${OS}" in
  Darwin) TIME_RSS_ARGS=(-l); RSS_LABEL="maximum resident set size" ;;
  Linux) TIME_RSS_ARGS=(-v); RSS_LABEL="Maximum resident set size" ;;
  *) die "unsupported platform: ${OS}" ;;
esac

# ---------------------------------------------------------------------------
# 2. Environment: fake key, no proxies for loopback, no promptfoo phone-home
# ---------------------------------------------------------------------------
FAKE_KEY="bench-fake-$(python3 -c 'import secrets; print(secrets.token_hex(16))')"
export OPENAI_API_KEY="${FAKE_KEY}"
# Never touch real credentials: the config references the env var name only.
unset ANTHROPIC_API_KEY || true
# Keep all traffic on loopback even if a proxy is configured globally.
export NO_PROXY="127.0.0.1,localhost${NO_PROXY:+,${NO_PROXY}}"
export no_proxy="${NO_PROXY}"
# Disable promptfoo telemetry and update checks.
export PROMPTFOO_DISABLE_TELEMETRY=1
export PROMPTFOO_DISABLE_UPDATE_CHECK=1
export CI=1

# ---------------------------------------------------------------------------
# 3. Loopback-only OpenAI-compatible mock server (python3 stdlib, ephemeral port)
# ---------------------------------------------------------------------------
MOCK_SERVER_PID=""
TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/pruf-bench.XXXXXX")"
export PROMPTFOO_CONFIG_DIR="${TMP_DIR}/promptfoo"
cleanup() {
  if [[ -n "${MOCK_SERVER_PID}" ]] && kill -0 "${MOCK_SERVER_PID}" 2>/dev/null; then
    kill "${MOCK_SERVER_PID}" 2>/dev/null || true
    wait "${MOCK_SERVER_PID}" 2>/dev/null || true
  fi
  rm -rf "${TMP_DIR}"
}
trap cleanup EXIT INT TERM

MOCK_SERVER="${TMP_DIR}/mock_openai.py"
MOCK_PORT_FILE="${TMP_DIR}/mock.port"
cat > "${MOCK_SERVER}" <<'PYEOF'
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        request = json.loads(self.rfile.read(length))
        if request.get("model") == "bench-mock-model":
            with open(sys.argv[2], "a") as log:
                log.write(".")
        body = {
            "id": "chatcmpl-bench-mock",
            "object": "chat.completion",
            "created": 0,
            "model": "bench-mock-model",
            "choices": [
                {
                    "index": 0,
                    "message": {"role": "assistant", "content": "ok"},
                    "finish_reason": "stop",
                }
            ],
            "usage": {
                "prompt_tokens": 1,
                "completion_tokens": 1,
                "total_tokens": 2,
            },
        }
        payload = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, *args):
        pass

class MockServer(ThreadingHTTPServer):
    # Widen the listen backlog so the -j 16 burst never drops connections.
    request_queue_size = 64

# Server writes its ephemeral port to this file; loopback (127.0.0.1) only.
server = MockServer(("127.0.0.1", 0), Handler)
with open(sys.argv[1], "w", encoding="utf-8") as f:
    f.write(str(server.server_address[1]) + "\n")
server.serve_forever()
PYEOF

python3 "${MOCK_SERVER}" "${MOCK_PORT_FILE}" "${TMP_DIR}/calls" > /dev/null 2>&1 &
MOCK_SERVER_PID=$!

MOCK_PORT=""
for _ in $(seq 1 50); do
  if [[ -s "${MOCK_PORT_FILE}" ]]; then
    MOCK_PORT="$(head -n 1 "${MOCK_PORT_FILE}" | tr -d '[:space:]')"
    break
  fi
  if ! kill -0 "${MOCK_SERVER_PID}" 2>/dev/null; then
    die "loopback mock server exited during startup"
  fi
  sleep 0.1
done
if [[ -z "${MOCK_PORT}" ]] || ! [[ "${MOCK_PORT}" =~ ^[0-9]+$ ]]; then
  die "failed to start loopback mock server"
fi
MOCK_BASE_URL="http://127.0.0.1:${MOCK_PORT}/v1"

# Wait until the server answers (loopback only); fail on exhaustion.
server_ready=0
for _ in $(seq 1 50); do
  if python3 - <<PYEOF >/dev/null 2>&1
import urllib.request
urllib.request.urlopen("http://127.0.0.1:${MOCK_PORT}/v1/chat/completions", data=b"{}", timeout=1)
PYEOF
  then server_ready=1; break; fi
  sleep 0.1
done
if [[ "${server_ready}" -ne 1 ]]; then
  die "loopback mock server on ${MOCK_BASE_URL} never became ready"
fi
log "mock OpenAI-compatible server on ${MOCK_BASE_URL}"

# ---------------------------------------------------------------------------
# 4. Shared 100-case benchmark config (env-var references only)
# ---------------------------------------------------------------------------
CONFIG_FILE="${TMP_DIR}/promptfooconfig.yaml"
{
  printf 'description: pruf vs promptfoo local mock benchmark\n'
  printf 'prompts:\n  - "Answer: {{ q }}"\n'
  printf 'providers:\n'
  printf '  - id: openai:chat:bench-mock-model\n'
  printf '    config:\n'
  printf '      apiBaseUrl: %s\n' "${MOCK_BASE_URL}"
  printf '      apiKeyEnvar: OPENAI_API_KEY\n'
  printf 'tests:\n'
  for i in $(seq 0 99); do
    printf '  - vars:\n      q: benchmark question %03d\n' "${i}"
  done
} > "${CONFIG_FILE}"
log "wrote 100-case config to ${CONFIG_FILE}"

# Single working directory for every benchmark command below.
cd "${TMP_DIR}"

# ---------------------------------------------------------------------------
# 5. Benchmarks
# ---------------------------------------------------------------------------
BENCH_FAILURES=()

export PATH="${ROOT_DIR}/target/release:${PATH}"
log "pruf size: $(wc -c < "${PRUF_BIN}") bytes"
log "[1/3] fresh process startup (warm filesystem)"
hyperfine --shell=none --warmup 3 'pruf --version' 'promptfoo --version'

log "[2/3] 100-case mock eval throughput (--no-cache, -j 16)"
hyperfine --shell=none --warmup 1 --runs "${RUNS}" \
  'pruf eval -c promptfooconfig.yaml --no-cache -j 16' \
  'promptfoo eval -c promptfooconfig.yaml --no-cache -j 16 --no-write'

log "[3/3] peak RSS (single 100-case run under /usr/bin/time)"
run_rss() {
  local name="$1"; shift
  local out_file="${TMP_DIR}/${name}-rss.txt"
  if ! /usr/bin/time "${TIME_RSS_ARGS[@]}" "$@" > "${out_file}" 2>&1; then
    BENCH_FAILURES+=("${name} RSS run exited non-zero")
  fi
  local rss
  rss="$(grep -i "${RSS_LABEL}" "${out_file}" | head -n 1 || true)"
  if [[ -z "${rss}" ]]; then
    BENCH_FAILURES+=("${name} peak RSS not reported by /usr/bin/time")
  else
    log "${name} peak RSS: ${rss}"
  fi
}
run_rss pruf "${PRUF_BIN}" eval -c "${CONFIG_FILE}" --no-cache -j 16
run_rss promptfoo promptfoo eval -c "${CONFIG_FILE}" --no-cache -j 16 --no-write
expected=$((2 * (RUNS + 2) * 100))
[[ $(wc -c < calls) -eq ${expected} ]] || die "expected ${expected} mock requests"
log "verified ${expected} mock requests across warmups, timed and RSS runs"

# Print useful diagnostics before cleanup removes the temp files.
if [[ "${#BENCH_FAILURES[@]}" -gt 0 ]]; then
  printf '[bench-hyperfine] ERROR: benchmark incomplete: %s\n' \
    "${BENCH_FAILURES[*]}" >&2
  for pair in "pruf:${TMP_DIR}/pruf-rss.txt" "promptfoo:${TMP_DIR}/promptfoo-rss.txt"; do
    name="${pair%%:*}"
    file="${pair#*:}"
    if [[ -f "${file}" ]]; then
      printf '[bench-hyperfine] --- last lines of %s output (%s) ---\n' "${name}" "${file}" >&2
      tail -n 20 "${file}" >&2 || true
    fi
  done
  exit 1
fi

log "benchmark complete"
