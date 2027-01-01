# Arquitectura · RePubDroid

Documento dueño: `docs/adr/0001-tauri2-y-saf.md` (en `main`).

## Componentes previstos
- **`repubdroid-core` (Rust puro):** lectura/validación EPUB 2 y 3, detección de DRM (permitiendo fuentes ofuscadas IDPF/Adobe), sanitización de vista, cirugía XHTML por bloques, copia raw ZIP (`zip >= 9.10.1`), diario de recuperación (`journal`) y guardado atómico local.
- **Shell Tauri 2 (`src-tauri/` + UI mínima):** presenta la barra y el marco `<iframe sandbox="allow-same-origin">` sin `allow-scripts`.
- **Plugin Kotlin `repubdroid-saf`:** `ACTION_OPEN_DOCUMENT` (`type = "*/*"` + `takePersistableUriPermission` en `try/catch`), `ACTION_CREATE_DOCUMENT`, copia `InputStream.use` / `OutputStream.use` en `Dispatchers.IO`.
- **`MainActivity`:** `adjustResize` + `WindowInsetsCompat.Type.ime()` y endurecimiento `WebSettings` (`setBlockNetworkLoads(true)`, sin archivos/contenido/geolocalización/popups).

## Invariantes irrompibles
- Ningún texto escrito se pierde ante cierre, llamada, `onRenderProcessGone` o fallo de guardado.
- Archivos no editados se copian byte a byte; el archivo original no se toca hasta validar el `.epub` temporal local.
- Ningún script del EPUB se ejecuta ni accede a la red o fuera de su espacio.
