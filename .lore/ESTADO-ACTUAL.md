# ESTADO-ACTUAL · RePubDroid

- **Actualizado:** 2027-01-01
- **Etapa:** E0 cerrada · siguiendo hacia E1/E2 (núcleo Rust y fixtures EPUB).
- **Rama principal:** `main` en `a880c53` (PR #1 fusionado con `chequeos` en verde).
- **Rama memoria:** `memoria` al día con D-1..D-12.

## Hecho y comprobado
- E0 completo y fusionado: `AGENTS.md`, `CLAUDE.md`, `CONTEXT.md`, `README.md`, `docs/adr/0001-tauri2-y-saf.md`, `docs/SEGUNDA-PASADA.md`, `.gitattributes`, `.gitignore`, `.github/workflows/chequeos.yml`.
- CI `chequeos` en verde (`run 53218061542`: `memoria` 4s, `codigo` 3s).
- `gh api .../actions/secrets/public-key` respondió `key_id`; `total_count: 0` secrets aún.
- Director aprobó fusión de PR #1 y fijó D-12: trabajo estrictamente en la nube (nada en su PC).

## Pendiente
- **Director (Serie E):** elegir estrategia de keystore 100 % en la nube antes de publicar APK firmado.
- **Siguiente etapa técnica:** E1/E2 (`repubdroid-core` + fixtures EPUB sintéticos + EPUBCheck `5.4.0` en CI).
- **Sin probar aún:** compilación Android NDK `r28+`, EPUBCheck `5.4.0`, `iframe sandbox="allow-same-origin"` + `contenteditable` en Android WebView, emulador KVM en GitHub Actions y escritura de secrets (`PUT`).
