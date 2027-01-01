# AGENTS.md · RePubDroid

Relevo entre agentes: si la rama de trabajo tiene `HANDOFF.md`, léelo antes de empezar y compáralo con git.

## Arranque

1. Lee este archivo entero y `CONTEXT.md`.
2. Lee la memoria **sin cambiar de rama** desde `origin/memoria`:
   - `git fetch --no-tags --depth=1 origin memoria`
   - `git show origin/memoria:.lore/SUMMARY.md`
   - `git show origin/memoria:.lore/ESTADO-ACTUAL.md`
   - `git show origin/memoria:PLAN-MAESTRO.md` (al iniciar un hilo o planificar una etapa).
3. En el estado aprobado y las decisiones manda `origin/memoria:.lore/`; en el código manda `git`.

## Proyecto y valores

- **RePubDroid** (`repubdroid`, `applicationId`: `app.repubdroid.rust`): editor de EPUB adaptable y sin DRM, solo para Android, licencia MIT.
- **Valor 1:** reescribir un EPUB en Android conservando estilo e integridad, sin pérdida de texto, sin errores nuevos en EPUBCheck `5.4.0` respecto del original y con tiempos medidos.
- **Orden:** 1) Valor 1 con evidencia, 2) Trabajo autónomo, 3) Human-on-the-loop.
- **Idioma:** español latino neutro, con «tú», para respuestas, docs y UI. Respuestas bajo la skill `respuesta-condensada` (salvo los formatos propios de `orquestar-proyecto-con-agentes`).

## Lo que no se negocia

- **No perder texto nunca:** autoguardado en diario local (`journal`) + `onPause`; el archivo original no se toca hasta validar el `.epub` temporal local.
- **Preservar lo no editado:** copia raw ZIP (`raw_copy_file`) y cirugía XHTML solo en bloques modificados.
- **EPUB no confiable:** sin ejecutar `<script>`, sin red, sin salir del espacio privado (`zip >= 9.10.1` sin `.extract()`).
- **Repo público:** prohibido subir documentos del Director, claves (`.jks`, `.keystore`, `keystore.properties`), contraseñas o datos personales. Solo EPUB sintéticos en `fixtures/`.
- **Guardado a elección del usuario:** sobrescribir el original o guardar como copia nueva.
- **Alcance:** solo EPUB; no añadir funciones no pedidas (aparcarlas en `docs/SEGUNDA-PASADA.md`).

## Git, PR y memoria

- Quien escribe código sube solo a su rama (`feat/...`, `fix/...`), con `git add` por ruta.
- Solo quien orquesta abre el PR, tras revisar todo y con el CI `chequeos` en verde. **La fusión espera el sí del Director.**
- Solo quien orquesta escribe `PLAN-MAESTRO.md` y `.lore/` en la rama `memoria`.
- Si el Director pide handoff, crear `HANDOFF.md` en la rama de trabajo (<= 60 líneas), commitear y subir; borrarlo antes de abrir el PR.
- Nada destructivo ni reescritura de historial (`push --force`, `reset --hard`, `clean -fd`, `branch -D`).

## Evidencia

- Separar comprobado / cómo se comprobó / sin probar. No afirmar que algo funciona sin ejecutarlo.
- Todo cambio de comportamiento lleva prueba en rojo antes y en verde después.
- No relajar pruebas, avisos ni umbrales para pasar.

## Comprobaciones

| Tipo | Herramienta | Comando | Estado |
|---|---|---|---|
| Memoria y topes | Git + bash en CI | `.github/workflows/chequeos.yml` (`memoria`) | Activo |
| Estructura repo | bash en CI | `.github/workflows/chequeos.yml` (`codigo`) | Activo |
| Rust formato | `cargo fmt` | `cargo fmt --check` | Pendiente (al crear `Cargo.toml`) |
| Rust linter | `cargo clippy` | `cargo clippy --all-targets -- -D warnings` | Pendiente (al crear `Cargo.toml`) |
| Rust pruebas | `cargo test` | `cargo test --workspace` | Pendiente (al crear `Cargo.toml`) |
| Validación EPUB | EPUBCheck `5.4.0` | `java -jar epubcheck.jar ...` | Pendiente (al crear fixtures) |
| Rendimiento final | `optimize-rust-performance` | Benchmarks release reproducibles | Pendiente (etapa E8) |

## Skills por etapa

- **Todo el proyecto:** `orquestar-proyecto-con-agentes`, `orquestar-proyecto-con-agentes-multiagente`, `respuesta-condensada`, `github`.
- **Etapa E8 (auditoría final):** `optimize-rust-performance`.

## Cuándo escalar al Director

Solo para: 1) cambios de alcance o funciones extra, 2) cambios de arquitectura/ADR, 3) acciones irreversibles o públicas (fusión, release, borrado de datos), 4) pasos con su cuenta o keystore (explicados de a uno y en simple).

## Entorno (ficha del agente actual · 2027-01-01)

- **Identidad:** Antigravity remoto · DevBox Linux x86_64 · 4 CPUs, 15 GiB RAM, 85 GiB libres · bash.
- **Instrucciones:** carga `AGENTS.md` del repo.
- **Skills:** instaladas en sesión (`orquestar-proyecto-con-agentes`, `orquestar-proyecto-con-agentes-multiagente`, `respuesta-condensada`, `optimize-rust-performance`, `github`).
- **Toolchain presente:** `rustc 1.100.0`, `cargo 1.100.0`, OpenJDK `21`, Gradle, Node `22`, `gh` autenticado como `juanfernandezzz`, `/opt/android-sdk` (`android-34/35/36`, `build-tools` `33.0.2/34.0.0/35.0.0`).
- **Faltante en esta VM:** sin `/dev/kvm` (no corre emulador Android rápido), sin NDK `r28+`, sin targets Rust Android, sin Tauri CLI ni EPUBCheck todavía.
- **GitHub y CI:** push HTTPS vía helper del plugin GitHub; runners `ubuntu-24.04` x64 sí ofrecen `/dev/kvm`.
- **Subagentes:** disponibles (`research`, `self`, `browser`) para revisión independiente con contexto limpio.
- **Guardas:** no ejecutar acciones destructivas ni tocar claves/secretos.
