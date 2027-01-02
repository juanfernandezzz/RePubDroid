# ESTADO-ACTUAL · RePubDroid

- **Actualizado:** 2027-01-02
- **Etapa:** Etapa 1 · Corte vertical completo (no avanzar a Etapa 2+ hasta validación en teléfono).
- **Rama principal:** `main` en `a880c53` (PR #1 E0 fusionado).
- **Rama activa:** `feat/etapa1-vertical` en `d965086` (PR #2 listo para revisión, sin fusionar).

## Hecho y comprobado
- **Núcleo Rust (`repubdroid-core`) y fixtures:** 10 EPUB sintéticos; `cargo fmt`, `clippy -D warnings`, `cargo test` (12/12) y EPUBCheck `5.4.0` (11/11 en 0 fatals/errors/warnings/infos) en verde.
- **App Tauri 2 + `repubdroid-saf`:** protocolo `repub://`, CSP estricta, `sandbox="allow-same-origin"`, SAF sin `.detachFd()`, `onPause(AppCompatActivity)`, `SaveInFlightGuard` (`AtomicBool`), `clippy --target aarch64-linux-android -D warnings` OK.
- **Firma en la nube (D-13):** 4 GitHub Secrets configurados; copia temporal `/tmp/rpd-key.y6hXXQ/release.jks` destruida con `shred` tras verificar firma v2 en CI.
- **CI en verde (PR #2, commit `d965086`):**
  - `chequeos` run `53223879990` (1m 16s): `memoria`, formato, linter, tests, Vite, EPUBCheck `5.4.0`.
  - `android-apk` run `53223880009` (7m 24s): APK firmados `app-arm64-release.apk` (8.4 MB) y `app-x86_64-release.apk` (9.1 MB), `versionCode=14`, artefacto `repubdroid-signed-apk-v14`.
- **Verificación binaria APK v14:** firma v2 OK (`SHA-256: 1d6c04a9fdba15d6285897ffad6c953ead4ff017fd1dfc55bb36196609d7a8e3`), `zipalign -c -P 16 4`, 4 segmentos `LOAD` en `0x4000`, cero `INTERNET`, clases `RepubDroidSafPlugin` conservadas tras R8.
- **Smoke test emulador API 35 (KVM):** `TotalTime` frío 3737 ms (1.er arranque) / 2234 ms (tras `adb install -r`); `TOTAL PSS` 73296 KB; proceso vivo sin crashes en `logcat` filtrado.

## Pendiente y sin probar
- **Captura emulador:** `emulator-home.png` quedó tapada por diálogo ANR de Pixel Launcher recién arrancado; renderizado visual sin verificar en pantalla.
- **Teléfono real:** proveedores SAF reales, teclado Gboard/Samsung, llamada entrante, guardado sobrescribir/copia y apertura en lectores externos.
- **Host Linux:** tests unitarios de `src-tauri` no ejecutados en CI (sin WebKitGTK).
- **Director:** descargar `repubdroid-signed-apk-v14`, probar Etapa 1 en teléfono y decir «fusiona PR #2».
