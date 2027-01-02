# SUMMARY · RePubDroid

Editor de EPUB solo para Android (Rust + Tauri 2 + plugin Kotlin SAF mínimo). Repositorio público MIT: `juanfernandezzz/RePubDroid`. `applicationId`: `app.repubdroid.rust`.

## Estado breve
- **Modo:** `multiagente` (`HANDOFF.md` en `fix/primer-apk`). Trabajo 100 % en la nube (D-12).
- **Rama de memoria:** `memoria` (`PLAN-MAESTRO.md` + `.lore/`).
- **PR #2 (`feat/etapa1-vertical`, `d965086`):** **no fusionar** (fallas reales en teléfono).
- **Rama activa:** `fix/primer-apk` (relevo hacia hilo nuevo; encargo en `docs/ENCARGO-REDISENO.md`).
- **Firma release:** existe **solo** en los 4 Secrets de GitHub Actions, sin otra copia (D-13, D-14).
- **Pendiente del Director:** adjuntar `prueba-de-estilos.epub` y `muestra-con-diseno.epub` y abrir hilo nuevo con `HANDOFF.md`.

## Mapa de memoria
- [ESTADO-ACTUAL.md](ESTADO-ACTUAL.md): avance vigente, fallas reportadas y próximo paso.
- [decisiones.md](decisiones.md): registro D-1..D-14 (fecha y motivo).
- [arquitectura.md](arquitectura.md): enlaces a ADR e invariantes.
- [convenciones.md](convenciones.md): idioma, git, seguridad y pruebas.
- [PLAN-MAESTRO.md](../PLAN-MAESTRO.md): alcance, etapas, riesgos y fuentes.
