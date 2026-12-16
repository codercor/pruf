#!/bin/sh
set -eu

# Share Cargo target cache across Orca child worktrees when available,
# or keep local target isolated cleanly. Never write secrets here.
if [ -n "${ORCA_ROOT_PATH:-}" ] && [ -d "${ORCA_ROOT_PATH}" ]; then
  echo "pruf worktree initialized from ${ORCA_ROOT_PATH}"
fi

# Verify Rust toolchain is reachable
cargo --version
rustc --version
