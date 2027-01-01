# CONTEXT · Glosario de RePubDroid

- **EPUB adaptable (*reflowable*):** EPUB cuyo texto se reacomoda según el ancho y tamaño de fuente, sin maquetación fija (*fixed-layout*).
- **`spine`:** lista ordenada de capítulos en el archivo OPF del EPUB; el orden se preserva sin cambios.
- **Cuadro:** contenedor estilizado del propio EPUB (por ejemplo `<div class="nota">` o `<aside class="destacado">`) que debe crecer o achicarse con el texto sin recortar ni encimar.
- **SAF (*Storage Access Framework*):** selector de documentos de Android que entrega URIs `content://` en lugar de rutas de disco normales.
- **`repubdroid-core`:** crate en Rust puro con lectura, validación, sanitización de vista, cirugía XHTML, copia raw ZIP y diario de recuperación.
- **`repubdroid-saf`:** plugin Kotlin mínimo para Tauri 2 que abre (`ACTION_OPEN_DOCUMENT`), copia con `InputStream.use`/`OutputStream.use` sin `detachFd()`, y guarda (sobrescribiendo o con `ACTION_CREATE_DOCUMENT`).
- **`journal` (diario):** archivo de recuperación en almacenamiento privado de la app (`filesDir`) donde se vuelca cada cambio antes de exportar al EPUB destino.
- **Fixture:** EPUB sintético y sin datos personales creado para pruebas automáticas en `fixtures/`.
- **EPUBCheck:** validador oficial W3C/DAISY (`5.4.0` en este proyecto) usado para verificar que el guardado no introduce errores nuevos.
