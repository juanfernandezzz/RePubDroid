# RePubDroid

Editor de EPUB adaptable solo para Android, con lógica en Rust e interfaz en Tauri 2 (`app.repubdroid.rust`).

## Qué busca lograr

- Abrir un EPUB sin DRM y verlo con su propio estilo (títulos, cuadros, colores, listas, tablas e imágenes).
- Editar directamente sobre la página, sin ver código HTML.
- Dejar que los cuadros crezcan o se achiquen con el texto, sin cortes ni superposiciones.
- Dar formato básico: negrita, cursiva, títulos, listas y cuadros del propio documento.
- Guardar un EPUB válido eligiendo entre sobrescribir el original o crear una copia.

Funciona sin internet, sin cuentas y sin recolectar datos. Trabaja solo con EPUB.

## Reglas principales

- Tu texto no se pierde ante cierres, llamadas ni fallos de guardado.
- Lo que no editaste queda igual.
- Los EPUB se tratan como archivos no confiables (sin scripts, sin red, sin salir de su espacio).
- Este repositorio es público: nunca contiene documentos personales ni claves de firma.

## Estado y continuidad

- **Etapa actual:** E0 · Infraestructura (sin código de la app todavía).
- **Plan y memoria para agentes:** rama `memoria` (`PLAN-MAESTRO.md` y `.lore/`).
- **Instrucciones del repo:** [AGENTS.md](AGENTS.md).
- **Arquitectura:** [ADR-0001](docs/adr/0001-tauri2-y-saf.md).
- **Licencia:** [MIT](LICENSE).
