# ESTADO-ACTUAL · RePubDroid

- **Actualizado:** 2027-01-01
- **Etapa:** E0 · Infraestructura (sin código de la app aún).
- **Rama principal:** `main` en `6b6a0eeb2983fb937fdf494ead3e01336342d340` (solo `LICENSE` MIT).
- **Rama E0:** `feat/e0-infraestructura` (lista para revisión/PR hacia `main`).

## Hecho y comprobado
- Investigación oficial de Tauri 2 (`2.13.1`), `wry` (`0.58.3`), `tauri-plugin-fs` (`2.8.0`), `tauri-plugin-dialog` (`2.9.0`), `tauri-plugin-android-fs` (`31.0.1`), `zip` (`9.10.1`), `quick-xml` (`0.43.0`), `roxmltree` (`0.21.3`) y EPUBCheck (`5.4.0`).
- Verificación de secrets en GitHub: `total_count: 0` en `juanfernandezzz/RePubDroid`.
- Skills instaladas en esta sesión: `orquestar-proyecto-con-agentes`, `orquestar-proyecto-con-agentes-multiagente`, `respuesta-condensada`, `optimize-rust-performance`.
- Entorno VM: Linux x86_64, 4 CPUs, 15 GiB RAM, 85 GiB libres, `rustc 1.100.0`, Java 21, Gradle, Node 22, `/opt/android-sdk` (`android-34/35/36`). Sin `/dev/kvm`, sin NDK, sin targets Rust Android.
- Creada rama `memoria` con `PLAN-MAESTRO.md` y `.lore/`.

## Pendiente
- **Director:** confirmar fusión del PR de E0 y ejecutar Paso 1 de firma (`keytool -help` en su equipo).
- **Siguiente etapa técnica:** E1/E2 + esqueleto Rust (`repubdroid-core`) y fixtures EPUB sintéticos con EPUBCheck `5.4.0` en CI.
- **Sin probar aún:** compilación Android NDK r28, EPUBCheck `5.4.0`, `iframe sandbox="allow-same-origin"` + `contenteditable` en Android WebView, emulador KVM en GitHub Actions.
