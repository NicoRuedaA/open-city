#!/usr/bin/env bash
# Take the fixed pictures that show whether the players get closer to a photo.
#
#     tools/compare_realism.sh <face-app program> <output folder> [previous folder]
#
# Draws the faces of reference/realism-codes.txt up close, as portraits and
# small, in each place, with each expression, and head to toe in both outfits
# and every pose. With a previous folder it also puts both sets together
# (*-both.png, the previous one above). Prints how long a picture of every set
# takes, and the size of the data in the program. ONLY="close bodies" takes just
# those sets. Needs ImageMagick.
set -euo pipefail
program=$1 output=$2 previous=${3:-}
root=$(dirname "$0")/..
all=$root/reference/realism-codes.txt
mkdir -p "$output"
some=$output/some-codes.txt
sed -n '2p;6p;8p;10p' "$all" >"$some"

take() { # name, pictures per row, file with codes, options of the program
  local name=$1 columns=$2 codes=$3 folder line
  shift 3
  if [[ -n ${ONLY:-} && " $ONLY " != *" $name "* ]]; then return; fi
  folder=$output/$name
  rm -rf "${folder:?}"
  line=$("$program" batch --codes "$codes" --output "$folder" "$@" | tail -1)
  # "12 portraits in 1.0 s: ..."
  awk -v name="$name" '{ printf "%-12s %3d pictures %7.3f s each\n", name, $1, $4 / $1 }' <<<"$line"
  local files=()
  while read -r code; do
    files+=("$folder/$(tr -c 'a-zA-Z0-9\n' '-' <<<"$code").png")
  done <"$folder/codes.txt"
  magick montage "${files[@]}" -tile "${columns}x" -geometry +0+0 "$output/$name.png"
  if [[ -n $previous && -f $previous/$name.png ]]; then
    magick "$previous/$name.png" "$output/$name.png" -append "$output/$name-both.png"
  fi
}

take close 4 "$all" --size 640 --zoom 1.4 --turn 12 --lens 1.5
take portrait 6 "$all" --size 400
take small 12 "$all" --size 128
for place in passport stadium daylight overcast sunset; do
  take "$place" 6 "$all" --size 330 --lighting "$place" --turn 10
done
for expression in alert soft focused smile angry sad tired; do
  take "$expression" 4 "$some" --size 480 --zoom 1.3 --turn 8 --expression "$expression"
done
take bodies 6 "$all" --size 700 --body yes
take street 6 "$all" --size 700 --body yes --clothes street
for pose in ready waving celebrating talking walking running; do
  take "$pose" 4 "$some" --size 500 --body yes --pose "$pose"
done
du -cb "$root"/crates/*/data | awk 'END { printf "data: %.1f MB\n", $1 / 1e6 }'
