# ESTADO-ACTUAL · RePubDroid

- **Actualizado:** 2027-01-02
- **Etapa:** Relevo hacia Fase 1 (errores del primer APK) + Fase 2 (rediseño UI desde cero).
- **Rama principal:** `main` en `a880c53` (PR #1 E0 fusionado).
- **PR #2 (`feat/etapa1-vertical`, `d965086`):** abierto, **no fusionar** por ahora (D-14).
- **Rama de relevo:** `fix/primer-apk` (desde `d965086`), con `docs/ENCARGO-REDISENO.md`, 8 skills en `.agents/skills/` y `HANDOFF.md`.

## Hecho y comprobado (Etapa 1 / PR #2)
- `chequeos` run `53223879990` (1m 16s): `memoria`, `fmt`, `clippy -p repubdroid-core`, `cargo test` (12/12), Vite y EPUBCheck `5.4.0` (11/11 en 0 errores/avisos).
- `android-apk` run `53223880009` (7m 24s): artefacto `repubdroid-signed-apk-v14` (`arm64` 8.4 MB, `x86_64` 9.1 MB, `versionCode=14`, firma v2 `SHA-256: 1d6c04a9...a8e3`, 16 KB `0x4000`, cero `INTERNET`, R8 conserva `RepubDroidSafPlugin`).
- Emulador API 35 KVM: arranque frío 3737 ms / 2234 ms (tras `-r`); `TOTAL PSS` 73296 KB; sin crashes en `logcat`.
- Firma: existe **solo** en los 4 GitHub Secrets (`ANDROID_KEY_*`), sin otra copia; keystore temporal destruido con `shred` (D-13).

## Fallas reportadas por el Director en teléfono real (D-14)
- **Error 1:** textos anidados no editables (`div.meta-bar`, `footer.final-disclaimer`, casos A-H).
- **Error 2:** ediciones perdidas tras cierre pese a mostrar «Borrador guardado» (hipótesis: sesión no asociada al libro por contenido).
- **Error 3:** cierre de la app al tocar repetidamente texto no editable (causa desconocida; hipótesis: `onRenderProcessGone` + `recreate()`).
- **Punto 4 y Mejora 5:** verificar renderizado de EPUB estilizados reales sin ANR y añadir índice `h1`/`h2`/`h3` sobre scroll continuo.
- **Fase 2:** rediseño total de la interfaz desde cero (`Operate`, `impeccable` + `accessibility`), en PR separado tras PARADA 1.

## Pendiente y sin probar
- **Director:** adjuntar `prueba-de-estilos.epub` y `muestra-con-diseno.epub` (no llegaron adjuntos en el relevo) y abrir hilo nuevo en `fix/primer-apk`.
- **Sin probar:** captura visual sin ANR de Pixel Launcher, proveedores SAF reales, IME, llamada entrante, lectores externos, tests `src-tauri` en Linux (sin WebKitGTK), upgrade entre dos `versionCode` distintos.
