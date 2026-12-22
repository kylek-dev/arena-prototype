#!/usr/bin/env bash
# Give an account on the LOCAL Docker stack Materials and items, for testing
# the forge, infusions and titles without playing for them.
#
#   scripts/dev/grant-local.sh 'Jax#9135' --materials 5000 --infusions --titles
#
# It talks only to the local containers (arena-identity-db-1,
# arena-economy-db-1) through `docker exec`; it cannot reach any other
# server. Every grant is written to the ledger with reason "admin". Reload
# the page (or reopen the inventory) to see it.
set -euo pipefail

usage() {
  echo "usage: $0 'Name#1234' [--materials N] [--infusions] [--titles] [--all]" >&2
  exit 2
}
[ $# -ge 1 ] || usage
handle=$1
shift
materials=0
kinds=()
while [ $# -gt 0 ]; do
  case $1 in
    --materials) materials=${2:?}; shift 2 ;;
    --infusions) kinds+=(weapon_glow); shift ;;
    --titles) kinds+=(title); shift ;;
    --all) kinds+=(weapon_glow title dye banner spell_look); shift ;;
    *) usage ;;
  esac
done
[[ $handle =~ ^([A-Za-z0-9]+)#([0-9]{1,4})$ ]] || usage
name=${BASH_REMATCH[1]}
number=$((10#${BASH_REMATCH[2]}))
[[ $materials =~ ^[0-9]+$ ]] || usage

psql_in() { # container, then SQL on stdin
  docker exec -i "$1" sh -c 'psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atq'
}

account=$(printf "SELECT id FROM accounts WHERE handle_name = '%s' AND handle_number = %d;\n" \
  "$name" "$number" | psql_in arena-identity-db-1)
[ -n "$account" ] || { echo "no account $handle on the local stack" >&2; exit 1; }

root=$(cd "$(dirname "$0")/../.." && pwd)
items=$(python3 -I - "$root/crates/arena-world/src/economy/catalogue.json" "${kinds[@]}" <<'EOF'
import json, sys
path, kinds = sys.argv[1], set(sys.argv[2:])
data = json.load(open(path))
items = data["items"] if isinstance(data, dict) else data
print(" ".join(i["id"] for i in items if i["kind"] in kinds))
EOF
)

now=$(date +%s)
entry="admin-$now-$RANDOM"
{
  echo "BEGIN;"
  echo "INSERT INTO progress (account) VALUES ($account) ON CONFLICT DO NOTHING;"
  echo "UPDATE progress SET materials = materials + $materials WHERE account = $account;"
  echo "INSERT INTO ledger (id, account, at, reason, experience, marks, glory, materials)
        VALUES ('$entry', $account, $now, 'admin', 0, 0, 0, $materials);"
  for item in $items; do
    echo "INSERT INTO owned (account, item, acquired, source)
          VALUES ($account, '$item', $now, '$entry') ON CONFLICT DO NOTHING;"
  done
  echo "COMMIT;"
  echo "SELECT 'materials now ' || materials FROM progress WHERE account = $account;"
  echo "SELECT 'items owned ' || count(*) FROM owned WHERE account = $account;"
} | psql_in arena-economy-db-1
