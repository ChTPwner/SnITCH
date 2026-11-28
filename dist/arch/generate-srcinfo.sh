#!/usr/bin/env bash
set -euo pipefail

useradd --create-home builder
chown -R builder:builder dist/arch
su builder -s /bin/bash -c 'cd "$GITHUB_WORKSPACE/dist/arch" && makepkg --printsrcinfo' > dist/arch/.SRCINFO
