#!/bin/sh
set -eu

swift_bin="$1"
server="$2"
app="$3"
contents="$app/Contents"
resources="$contents/Resources"

mkdir -p "$contents/MacOS" "$resources/config"
cp macos/Info.plist "$contents/Info.plist"
cp "$swift_bin/Kangaroo" "$contents/MacOS/Kangaroo"
cp "$server" "$contents/MacOS/kangaroo-server"
for bundle in "$swift_bin"/Kangaroo_Kangaroo.bundle "$swift_bin"/Kangaroo_Kangaroo.resources; do
    if [ -d "$bundle" ]; then
        ditto "$bundle" "$resources/$(basename "$bundle")"
    fi
done
cp assets/kangaroo-app.png "$resources/AppIcon.png"
cp assets/kangaroo-menubar.png "$resources/KangarooMark.png"
cat > "$resources/Credits.html" <<'CREDITS'
<p>City and region data from <a href="https://www.geonames.org/">GeoNames</a>,
licensed under <a href="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</a>.
The bundled data is a Canada and United States subset.</p>
CREDITS
for config in data/config/*; do
    if [ -f "$config" ]; then
        cp "$config" "$resources/config/"
    fi
done
