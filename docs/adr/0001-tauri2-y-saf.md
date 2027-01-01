# ADR-0001 · Tauri 2 con plugin Kotlin SAF mínimo y vista aislada

- **Fecha:** 2027-01-01
- **Estado:** Aceptada por el Director (D-1, D-3, D-4, D-8, D-9, D-10, D-11)

## Contexto

RePubDroid necesita abrir cualquier EPUB adaptable sin DRM desde Android, mostrar su HTML/CSS real, editar texto directamente en cuadros que crezcan con el contenido y volver a guardar un EPUB válido. La lógica va en Rust y el punto de partida es Tauri 2.

La revisión de fuentes oficiales el 2027-01-01 encontró fallos reales en los plugins actuales para Android:
- `tauri-plugin-fs` (`2.8.0`): `FsPlugin.kt` llama a `parcelFileDescriptor?.detachFd()` y produce archivos de 0 bytes en `content://` ([plugins-workspace#3356](https://github.com/tauri-apps/plugins-workspace/issues/3356)).
- `tauri-plugin-dialog` (`2.9.0`): `DialogPlugin.kt` usa `ACTION_GET_CONTENT` en lugar de `ACTION_OPEN_DOCUMENT`.
- `tauri-plugin-android-fs` (`31.0.1`): también usa `detachFd()` sin `close()` por defecto ([tauri-plugin-android-fs#16](https://github.com/aiueo13/tauri-plugin-android-fs/issues/16)).
- `tauri-apps/tauri#10631`: en Android 15/16 (`edge-to-edge`) `visualViewport` no se encoge solo con el teclado.
- `tauri-apps/wry#1901`: `RustWebViewClient` no maneja `onRenderProcessGone`, y `RustWebView.kt` habilita geolocalización y popups JS por defecto.

## Decisión

1. **Mantener Tauri 2 (`2.13.1`)** con `applicationId = "app.repubdroid.rust"`, pero **sin** usar `tauri-plugin-fs`, `tauri-plugin-dialog` ni `tauri-plugin-android-fs` para `content://`.
2. **Plugin Kotlin propio `repubdroid-saf`** (API oficial de plugins móviles de Tauri 2):
   - Apertura con `ACTION_OPEN_DOCUMENT` (`type = "*/*"`) y `takePersistableUriPermission` en `try/catch`; Rust valida los bytes reales de EPUB.
   - Copia de entrada/salida con `InputStream.use` / `OutputStream.use` + `flush()` en `Dispatchers.IO`, hacia/desde `filesDir` privado. Nunca `detachFd()`.
   - Al guardar, Rust construye y valida primero un `.epub` temporal local; luego el usuario elige entre sobrescribir el URI original o crear una copia (`ACTION_CREATE_DOCUMENT`).
3. **Núcleo `repubdroid-core` en Rust puro:** `zip >= 9.10.1` sin `.extract()` (parches `RUSTSEC-2026-0367/0368/0369` y `CVE-2026-115905`), `raw_copy_file` para entradas intactas, cirugía XHTML por bloques y diario de recuperación (`journal`).
4. **Aislamiento de EPUB en WebView:** cada capítulo se sirve dentro de `<iframe sandbox="allow-same-origin">` **sin `allow-scripts`**, con CSP `default-src 'none'; script-src 'none'; connect-src 'none'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:` y sanitización solo en la vista de edición. En `MainActivity.onWebViewCreate`: `setBlockNetworkLoads(true)`, `allowFileAccess = false`, `allowContentAccess = false`, `javaScriptCanOpenWindowsAutomatically = false`, `setGeolocationEnabled(false)`, más `adjustResize` + `WindowInsetsCompat.Type.ime()`.
5. **NDK `r28+`** para alineación de páginas de memoria de 16 KB en Android.

## Consecuencias

- Se conserva Tauri 2 y el trabajo de UI web, evitando los bugs conocidos de `detachFd()`.
- La muerte del renderizador WebView (`wry#1901`) sigue requiriendo autoguardado agresivo al diario local en Rust + `onPause`.
- Alternativa descartada por ahora: Kotlin/Compose + WebView nativo + Rust vía JNI/UniFFI (se reabriría solo si la Etapa 1 revela fricción bloqueante con `wry` o IME).
