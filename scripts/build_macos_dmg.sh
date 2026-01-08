#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_dir="${root_dir}/dist/SelftDesk.app"
dmg_dir="${root_dir}/dist/dmg"
dmg_path="${root_dir}/dist/SelftDesk.dmg"

"${root_dir}/scripts/build_macos_app.sh"

rm -rf "${dmg_dir}" "${dmg_path}"
mkdir -p "${dmg_dir}"
cp -R "${app_dir}" "${dmg_dir}/"
ln -s /Applications "${dmg_dir}/Applications"

hdiutil create -volname "SelftDesk" -srcfolder "${dmg_dir}" -ov -format UDZO "${dmg_path}"
echo "Built ${dmg_path}"
