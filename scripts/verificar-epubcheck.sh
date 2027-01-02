#!/usr/bin/env bash
set -euo pipefail

# Verifica todos los fixtures sintéticos válidos con EPUBCheck 5.4.0 y compara
# original vs editado (sin errores ni fatals nuevos).
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EPUBCHECK_JAR="${EPUBCHECK_JAR:-$HOME/.local/share/tools/epubcheck-5.4.0/epubcheck.jar}"

if [ ! -f "$EPUBCHECK_JAR" ]; then
  echo "::error::No se encontró EPUBCheck en $EPUBCHECK_JAR"
  exit 1
fi

echo "Usando EPUBCheck: $(java -jar "$EPUBCHECK_JAR" --version)"

for f in basico_epub3.epub basico_epub2.epub caja_altura_fija.epub documento_largo.epub con_fuente_ofuscada.epub; do
  target="$REPO_ROOT/fixtures/$f"
  echo "--- Validando $f ---"
  java -jar "$EPUBCHECK_JAR" "$target"
done

TMP_OUT="$(mktemp -d)"
trap 'rm -rf "$TMP_OUT"' EXIT

echo "--- Generando y validando roundtrip editado ---"
cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p repubdroid-core --bin verify_roundtrip -- "$REPO_ROOT/fixtures" "$TMP_OUT"

for f in "$TMP_OUT"/*.epub; do
  echo "--- Validando salida $(basename "$f") ---"
  java -jar "$EPUBCHECK_JAR" "$f"
done

echo "EPUBCheck 5.4.0: todos los fixtures y salidas editadas pasaron sin errores."
