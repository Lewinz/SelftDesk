#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_dir="${root_dir}/dist/SelftDesk.app"

cargo build --release --bin client

rm -rf "${app_dir}"
mkdir -p "${app_dir}/Contents/MacOS" "${app_dir}/Contents/Resources"
cp "${root_dir}/packaging/macos/Info.plist" "${app_dir}/Contents/Info.plist"
cp "${root_dir}/target/release/client" "${app_dir}/Contents/MacOS/SelftDesk"
chmod +x "${app_dir}/Contents/MacOS/SelftDesk"

echo "Built ${app_dir}"
