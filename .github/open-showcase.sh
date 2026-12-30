#!/usr/bin/env bash
# usage: open-showcase.sh <screenshot command>
# Fails if the Showcase closes by itself. Saves what the screen shows to showcase.png.
set -euo pipefail

target/debug/ruxtui-showcase &
showcase=$!
sleep 15
kill -0 "$showcase"
"$@" showcase.png
kill "$showcase"
