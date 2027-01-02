# HANDOFF · RePubDroid

Foto del relevo. El estado aprobado y las decisiones están en `.lore/`, rama `memoria`.

- Entrega: Antigravity remoto (DevBox Linux x86_64) · 2027-01-02 01:31 UTC
- Rama: `fix/primer-apk` (desde `feat/etapa1-vertical` `d965086`) · Commit del trabajo: `018f546`
- PR #2 (`feat/etapa1-vertical`, `d965086`): **no fusionar** (D-14). `memoria`: `586d3e9`.
- Roles que pasan: agente de código y orquestador

## Objetivo
Ejecutar Fase 1 (errores del primer APK) y luego Fase 2 (rediseño UI desde cero en modo `Operate`), respetando PARADAS 1, 2 y 3 y PR separados. Encargo completo: [`docs/ENCARGO-REDISENO.md`](docs/ENCARGO-REDISENO.md).

## Hecho y comprobado
- CI `chequeos` run `53223879990` (1m 16s): `memoria`, `cargo fmt`, `clippy -p repubdroid-core -D warnings`, `cargo test` (12/12), Vite, EPUBCheck `5.4.0` (11/11 en 0 errores/avisos).
- CI `android-apk` run `53223880009` (7m 24s): artefacto `repubdroid-signed-apk-v14` (`app-arm64-release.apk` 8.4 MB, `app-x86_64-release.apk` 9.1 MB, `versionCode=14`, firma v2 `SHA-256: 1d6c04a9...a8e3`, `zipalign -c -P 16 4`, 4 `LOAD` en `0x4000`, cero `INTERNET`, `RepubDroidSafPlugin` conservado tras R8).
- Emulador API 35 KVM (`scripts/emulator-smoke.sh`): arranque frío 3737 ms / 2234 ms (tras `adb install -r`); `TOTAL PSS` 73296 KB; sin crashes en `logcat` filtrado.
- Local: `cargo check` y `cargo clippy -p repubdroid --lib --target aarch64-linux-android -- -D warnings` OK.
- `docs/ENCARGO-REDISENO.md` copiado literal y 8 skills instaladas en `.agents/skills/` (origen/licencias/hashes en `.agents/skills/ORIGEN.md`; `impeccable` vino de `.agents/skills/impeccable` por no existir `skills/impeccable`).

## A medias / pendiente de insumo
- **Faltan 2 fixtures del Director:** `prueba-de-estilos.epub` y `muestra-con-diseno.epub` no llegaron adjuntos en el relevo. Pedírselos al Director antes de cerrar las pruebas de Fase 1.
- **Sin probar en el informe anterior:** captura `emulator-home.png` tapada por ANR de Pixel Launcher; teléfono real (proveedores SAF, Gboard/Samsung, llamada entrante, guardado sobrescribir/copia, lectores externos); tests `src-tauri` en Linux (sin WebKitGTK); actualización real entre dos `versionCode` distintos.

## Probado y descartado
- `tauri-plugin-fs`/`dialog`/`android-fs` para `content://`: `detachFd()` (0 bytes) y `ACTION_GET_CONTENT` (ver `docs/adr/0001-tauri2-y-saf.md`).
- `minify: 'esbuild'` en Vite 8 (usa Oxc); `MutexGuard` en `save_epub` async (reemplazado por `SaveInFlightGuard` con `AtomicBool`); `set -o pipefail` inline en `android-emulator-runner@v2` (extraído a `scripts/emulator-smoke.sh`); `npm` sin script `"tauri"` (añadido en `package.json`).
- Gradle local en esta VM: Maven Central devuelve HTTP 429; la compilación APK corre en GitHub Actions.

## Por registrar
- Ninguna pendiente: D-1..D-14 ya están en `origin/memoria:.lore/decisiones.md` (`586d3e9`).

## Entorno y mañas
- VM: Linux x86_64, 4 CPUs, 15 GiB RAM, `rustc 1.100.0`, Java 21, Node 22, NDK `28.2.13676358`, EPUBCheck `5.4.0` en `~/.local/share/tools/epubcheck-5.4.0/epubcheck.jar`. Sin `/dev/kvm` ni WebKitGTK.
- Comandos: `cargo fmt --all --check`, `cargo clippy -p repubdroid-core --all-targets -- -D warnings`, `cargo test -p repubdroid-core`, `npm run build`, `EPUBCHECK_JAR=... bash scripts/verificar-epubcheck.sh`.
- **Clave de firma:** existe **solo** en los 4 GitHub Secrets (`ANDROID_KEY_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`, `ANDROID_KEYSTORE_PASSWORD`), sin otra copia (temporal borrada con `shred`, D-13). No cambiar, borrar ni mostrar. `repubdroid` aparece enmascarado (`***`) en logs CI.
- **Impeccable:** no se ejecutaron instaladores ni scripts; si `scripts/impeccable` no corre en el entorno nuevo, seguir `reference/`.

## Skills que debe cargar el hilo nuevo
- En `.agents/skills/`: `diagnosing-bugs`, `test-driven-development`, `verification-before-completion`, `rust-patterns`, `rust-testing`, `ponytail`, `impeccable`, `accessibility`.
- Del proyecto/sesión (si están disponibles): `orquestar-proyecto-con-agentes`, `orquestar-proyecto-con-agentes-multiagente`, `respuesta-condensada`.

## Siguiente paso
Empezar la **Fase 1** de [`docs/ENCARGO-REDISENO.md`](docs/ENCARGO-REDISENO.md) (reproducir y corregir Errores 1, 2 y 3, verificar Punto 4 y construir Mejora 5; pedir al Director `prueba-de-estilos.epub` y `muestra-con-diseno.epub` si aún no están en `fixtures/`).

## Cómo retomar
1. Lee enteros `AGENTS.md`, `HANDOFF.md`, `docs/ENCARGO-REDISENO.md` y, desde `origin/memoria`, `.lore/SUMMARY.md` y `.lore/ESTADO-ACTUAL.md`.
2. Compara con git: tras `018f546` solo debe estar el commit de `HANDOFF.md`. Corre `cargo test -p repubdroid-core` si el entorno tiene toolchain. Si algo no calza, manda git.
3. Dile al Director en pocas líneas qué recibiste, qué no calza y qué sigue, y empieza la Fase 1.
4. Trabaja en `fix/primer-apk`. No fusiones PR #2 ni publiques Releases sin el sí explícito del Director.
