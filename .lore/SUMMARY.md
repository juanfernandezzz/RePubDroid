# SUMMARY · RePubDroid

Editor de EPUB solo para Android (Rust + Tauri 2 + plugin Kotlin SAF mínimo). Repositorio público MIT: `juanfernandezzz/RePubDroid`. `applicationId`: `app.repubdroid.rust`.

## Estado breve
- **Modo:** `multiagente` (`HANDOFF.md` en rama de trabajo al relevar). Trabajo 100 % en la nube (D-12).
- **Rama de memoria:** `memoria` (`PLAN-MAESTRO.md` + `.lore/`).
- **Etapa actual:** Etapa 1 · Corte vertical (PR #2 abierto y en verde, pendiente de prueba en teléfono y sí del Director para fusionar).
- **Firma release:** 4 secrets activos en GitHub Actions; keystore temporal eliminado con `shred` (D-13).
- **Pendiente del Director:** descargar `repubdroid-signed-apk-v14` (`arm64`), probar Etapa 1 en teléfono y autorizar fusión de PR #2.

## Mapa de memoria
- [ESTADO-ACTUAL.md](ESTADO-ACTUAL.md): avance vigente, evidencia CI y próximo paso.
- [decisiones.md](decisiones.md): registro D-1..D-13 (fecha y motivo).
- [arquitectura.md](arquitectura.md): enlaces a ADR e invariantes.
- [convenciones.md](convenciones.md): idioma, git, seguridad y pruebas.
- [PLAN-MAESTRO.md](../PLAN-MAESTRO.md): alcance, etapas, riesgos y fuentes.
