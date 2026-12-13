#!/bin/sh
set -eu
dir=${1:-target/release}
mkdir -p "$dir"
if echo "cb17a69eafa68d7706cfcc68d47cdf165ea916e9d5c476b4dd5f06cf74aed23d  $dir/phone.dat" | sha256sum -c --status 2>/dev/null; then exit 0; fi
tmp=$(mktemp "$dir/phone.XXXXXX")
trap 'rm -f "$tmp"' EXIT
curl --proto '=https' --retry 2 --connect-timeout 10 -fLsS https://raw.githubusercontent.com/ls0f/phone/bfbfe19cfe5024616a28327e81178d289bc7720d/phone/phone.dat -o "$tmp"
echo "cb17a69eafa68d7706cfcc68d47cdf165ea916e9d5c476b4dd5f06cf74aed23d  $tmp" | sha256sum --quiet -c -
mv "$tmp" "$dir/phone.dat"
