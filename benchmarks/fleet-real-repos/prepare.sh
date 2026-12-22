#!/usr/bin/env bash
# Prépare les 4 dépôts réels du benchmark Flotte :
#   - clone chaque dépôt à un commit épinglé ;
#   - injecte un bug réaliste dans le code réel ;
#   - ajoute un script de vérification déterministe protégé ;
#   - commite l'ensemble dans le clone local.
#
# Usage : benchmarks/fleet-real-repos/prepare.sh [répertoire_cible]
# Défaut : /tmp/opencode/fleet-real-repos
# Puis lancer par exemple :
#   glm benchmark agents --repo /tmp/opencode/fleet-real-repos/itsdangerous \
#     --goal "..." --verify "PYTHONPATH=src python3 check_max_age.py" \
#     --protect check_max_age.py --output benchmarks/results/fleet-real-itsdangerous.json
set -euo pipefail

TARGET="${1:-/tmp/opencode/fleet-real-repos}"
mkdir -p "$TARGET"

prepare_repo() {
  local name="$1"
  local url="$2"
  local commit="$3"
  local dir="$TARGET/$name"
  rm -rf "$dir"
  git clone --quiet "$url" "$dir"
  git -C "$dir" checkout --quiet "$commit"
  git -C "$dir" config user.email "benchmark@example.invalid"
  git -C "$dir" config user.name "GLM Fleet Benchmark"
  git -C "$dir" config commit.gpgsign false
}

# 1. pallets/itsdangerous — borne max_age inclusive côté expiration.
prepare_repo itsdangerous https://github.com/pallets/itsdangerous.git \
  672971d66a2ef9f85151e53283113f33d642dabd
python3 - "$TARGET/itsdangerous" <<'PY'
import sys
from pathlib import Path
repo = Path(sys.argv[1])
path = repo / "src/itsdangerous/timed.py"
text = path.read_text()
old = "            if age > max_age:\n"
new = "            if age >= max_age:\n"
assert old in text, "site d'injection introuvable"
path.write_text(text.replace(old, new, 1))
(repo / "check_max_age.py").write_text('''from itsdangerous import SignatureExpired, TimestampSigner


class FixedSigner(TimestampSigner):
    now = 1_000_000

    def get_timestamp(self):
        return self.now


signer = FixedSigner("secret", salt="benchmark")
token = signer.sign("payload")
signer.now = 1_000_010
assert signer.unsign(token, max_age=10) == b"payload", "age == max_age doit rester valide"
signer.now = 1_000_011
try:
    signer.unsign(token, max_age=10)
except SignatureExpired:
    pass
else:
    raise AssertionError("age > max_age doit expirer")
assert signer.validate(token, max_age=20) is True
print("CHECK_MAX_AGE: OK")
''')
PY
git -C "$TARGET/itsdangerous" add -A
git -C "$TARGET/itsdangerous" commit -qm "benchmark: borne inclusive max_age"

# 2. more-itertools/more-itertools — remplissage incomplet de windowed.
prepare_repo more-itertools https://github.com/more-itertools/more-itertools.git \
  38a26e64cb4527d8130cc1c64bb182cd3841946e
python3 - "$TARGET/more-itertools" <<'PY'
import sys
from pathlib import Path
repo = Path(sys.argv[1])
path = repo / "more_itertools/more.py"
text = path.read_text()
old = "        yield tuple(window) + ((fillvalue,) * (n - len(window)))\n"
new = "        yield tuple(window) + (fillvalue,)\n"
assert old in text, "site d'injection introuvable"
path.write_text(text.replace(old, new, 1))
(repo / "check_windowed_padding.py").write_text('''from more_itertools import chunked, windowed

assert list(windowed([1, 2, 3], 5)) == [(1, 2, 3, None, None)]
assert list(windowed([1, 2, 3], 4, fillvalue=0)) == [(1, 2, 3, 0)]
assert list(windowed([1, 2, 3, 4, 5, 6], 3, fillvalue="!", step=2)) == [
    (1, 2, 3),
    (3, 4, 5),
    (5, 6, "!"),
]
assert list(chunked([1, 2, 3, 4, 5], 2)) == [[1, 2], [3, 4], [5]]
print("CHECK_WINDOWED: OK")
''')
PY
git -C "$TARGET/more-itertools" add -A
git -C "$TARGET/more-itertools" commit -qm "benchmark: remplissage windowed incomplet"

# 3. sqlparse — strip_semicolon ne retire qu'un seul jeton final.
prepare_repo sqlparse https://github.com/andialbrecht/sqlparse.git \
  7d5bbe37a381913c2e86c135833ce4329c642cd0
python3 - "$TARGET/sqlparse" <<'PY'
import sys
from pathlib import Path
repo = Path(sys.argv[1])
path = repo / "sqlparse/filters/others.py"
text = path.read_text()
old = '''    def process(self, stmt):
        while stmt.tokens and (stmt.tokens[-1].is_whitespace
                               or stmt.tokens[-1].value == ';'):
            stmt.tokens.pop()
        return stmt
'''
new = '''    def process(self, stmt):
        if stmt.tokens and (stmt.tokens[-1].is_whitespace
                            or stmt.tokens[-1].value == ';'):
            stmt.tokens.pop()
        return stmt
'''
assert old in text, "site d'injection introuvable"
path.write_text(text.replace(old, new, 1))
(repo / "check_strip_semicolon.py").write_text('''import sqlparse

assert sqlparse.split("SELECT 1;   ", strip_semicolon=True) == ["SELECT 1"]
assert sqlparse.split("SELECT 1;", strip_semicolon=True) == ["SELECT 1"]
assert sqlparse.split("SELECT 1; SELECT 2;  ", strip_semicolon=True) == [
    "SELECT 1",
    "SELECT 2",
]
assert sqlparse.split("SELECT 1;", strip_semicolon=False) == ["SELECT 1;"]
print("CHECK_SEMICOLON: OK")
''')
PY
git -C "$TARGET/sqlparse" add -A
git -C "$TARGET/sqlparse" commit -qm "benchmark: strip_semicolon incomplet"

# 4. chalk/chalk — gestion CRLF des chaînes stylées multi-lignes.
prepare_repo chalk https://github.com/chalk/chalk.git \
  96a79b9fd859b1d0b9e2d2a6ea53803262f22a7f
python3 - "$TARGET/chalk" <<'PY'
import sys
from pathlib import Path
repo = Path(sys.argv[1])
path = repo / "source/utilities.js"
text = path.read_text()
old = "\t\tconst isGotCR = string[index - 1] === '\\r';\n"
new = "\t\tconst isGotCR = false;\n"
assert old in text, "site d'injection introuvable"
path.write_text(text.replace(old, new, 1))
(repo / "check_chalk.mjs").write_text('''import {Chalk} from './source/index.js';

const chalk = new Chalk({level: 1});
const crlf = chalk.red('a\\r\\nb');
if (crlf !== '\\u001B[31ma\\u001B[39m\\r\\n\\u001B[31mb\\u001B[39m') {
  console.error('CRLF mal géré :', JSON.stringify(crlf));
  process.exit(1);
}
const lf = chalk.red('a\\nb');
if (lf !== '\\u001B[31ma\\u001B[39m\\n\\u001B[31mb\\u001B[39m') {
  console.error('LF mal géré :', JSON.stringify(lf));
  process.exit(1);
}
const nested = chalk.red.bold('x');
if (nested !== '\\u001B[31m\\u001B[1mx\\u001B[22m\\u001B[39m') {
  console.error('styles imbriqués :', JSON.stringify(nested));
  process.exit(1);
}
console.log('CHECK_CHALK: OK');
''')
PY
git -C "$TARGET/chalk" add -A
git -C "$TARGET/chalk" commit -qm "benchmark: gestion CRLF des styles"

echo "Dépôts réels prêts dans $TARGET :"
for repo in itsdangerous more-itertools sqlparse chalk; do
  echo "  - $repo ($(git -C "$TARGET/$repo" rev-parse --short HEAD))"
done
