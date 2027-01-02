# Decisiones · RePubDroid

Cada decisión lleva número, fecha, estado, motivo y dueño. Si una decisión cambia, se marca obsoleta y entra otra con número nuevo.

- **D-1 (2027-01-01 · vigente · Director):** Stack **Opción A**: Tauri 2 + plugin Kotlin SAF mínimo (`repubdroid-saf`). Motivo: mantener decisión de partida evitando los bugs de `detachFd()` y `ACTION_GET_CONTENT` en plugins existentes. Dueño: `docs/adr/0001-tauri2-y-saf.md`.
- **D-2 (2027-01-01 · vigente · Director):** Licencia **MIT** (ya existente en `LICENSE`).
- **D-3 (2027-01-01 · vigente · Director):** `applicationId` fijo: `app.repubdroid.rust`.
- **D-4 (2027-01-01 · vigente · Director):** Al guardar, **dejar que el usuario elija** entre sobrescribir el archivo original o guardar como copia nueva.
- **D-5 (2027-01-01 · obsoleta por D-13 · Director):** Sin secrets ni keystore en GitHub (`total_count: 0`). Guiar al Director de a un paso para crear el keystore fuera del repo y configurar los secrets.
- **D-6 (2027-01-01 · vigente · Director):** Modo `multiagente` para todo el proyecto (`orquestar-proyecto-con-agentes-multiagente`), respuestas con `respuesta-condensada`, y auditoría final con `optimize-rust-performance`.
- **D-7 (2027-01-01 · vigente · Orquestador):** Rama dedicada de memoria llamada `memoria`; rama principal `main`; `actions/checkout@v7` y `swatinem/rust-cache@v2` verificados en GitHub el 2027-01-01.
- **D-8 (2027-01-01 · vigente · Orquestador):** No usar `tauri-plugin-fs`, `tauri-plugin-dialog` ni `tauri-plugin-android-fs` para abrir/escribir `content://` hasta que corrijan `detachFd()`/`ACTION_GET_CONTENT`. Usar `InputStream.use`/`OutputStream.use` en `repubdroid-saf` sobre copias locales en `filesDir`.
- **D-9 (2027-01-01 · vigente · Orquestador):** Usar `zip >= 9.10.1` sin `.extract()` y con copia `raw_copy_file` para entradas no editadas. Motivo: parches `RUSTSEC-2026-0367/0368/0369`, `CVE-2026-115905` y preservación byte a byte.
- **D-10 (2027-01-01 · vigente · Orquestador):** Aislamiento de capítulos EPUB con `<iframe sandbox="allow-same-origin">` sin `allow-scripts`, CSP `script-src 'none'; connect-src 'none'`, sanitización solo en vista del editor y endurecimiento de `MainActivity.onWebViewCreate`.
- **D-11 (2027-01-01 · vigente · Orquestador):** NDK `r28+` para alineación automática de páginas de memoria de 16 KB en Android.
- **D-12 (2027-01-01 · vigente · Director):** «NO haremos nada en mi PC. Vamos a trabajar estrictamente en la nube.» Todo (compilación, keystore, secrets, CI, pruebas de emulador) ocurre en la VM en la nube y GitHub Actions; el teléfono del Director solo instala y prueba el APK.
- **D-13 (2027-01-01 · vigente · Director):** Opción **A**: generar el keystore release en la VM en la nube, subir los 4 secrets a GitHub Actions (`ANDROID_KEY_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`, `ANDROID_KEYSTORE_PASSWORD`) y destruir la copia temporal con `shred` tras verificar la firma v2 en CI (`SHA-256: 1d6c04a9fdba15d6285897ffad6c953ead4ff017fd1dfc55bb36196609d7a8e3`).
