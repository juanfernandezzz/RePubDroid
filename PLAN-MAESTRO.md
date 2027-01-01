# PLAN-MAESTRO · RePubDroid

- **Versión:** v1 (2027-01-01)
- **Repositorio:** `https://github.com/juanfernandezzz/RePubDroid` (público, licencia MIT)
- **Nombre:** `RePubDroid` (en código: `repubdroid`, `applicationId`: `app.repubdroid.rust`)
- **MODO:** `multiagente` (relevo mediante `HANDOFF.md` en la rama de trabajo cuando el Director lo pida)

## Qué es

Editor de EPUB solo para Android (lógica en Rust, interfaz en Tauri 2 con plugin Kotlin SAF mínimo). Permite abrir cualquier EPUB de texto adaptable sin DRM, editar el texto directamente sobre la página con su estilo propio, dejar que los cuadros crezcan sin cortarse ni encimarse, dar formato básico (negrita, cursiva, títulos, listas y cuadros del propio documento) y guardar un EPUB válido. Sin internet, sin cuentas y sin recolectar datos.

## Roles y productos

- **Director:** Juan (`juanfernandezzz`). Decide alcance, arquitectura, fusiones y pasos con su cuenta o clave de firma.
- **Chat y Agente de código (turno actual):** Antigravity remoto en DevBox Linux x86_64 (sin Chat separado, ambos roles pasan en `HANDOFF.md` al relevar).
- **Revisor:** subagente o sesión independiente sin contexto de implementación antes de cada cierre importante.

## Valores, en orden

1. **Valor 1 (evidencia):** reescribir un EPUB adaptable en Android conservando su estilo e integridad, sin pérdida de texto (ante cierre, llamada o guardado fallido), sin errores nuevos en EPUBCheck `5.4.0` respecto del original, y con tiempos medidos en emulador CI y teléfono real.
2. **Trabajo autónomo:** resolver errores y registrar decisiones en `.lore/`, parando solo en los puntos de decisión del Director.
3. **Human-on-the-loop:** pasos pequeños que el Director pueda instalar y probar en su teléfono; guía de a un paso cuando algo exige su equipo o cuenta.

## Decisiones del Director (palabras literales)

- Interfaz: «1 a» → Opción A: Tauri 2 + plugin Kotlin SAF mínimo (`repubdroid-saf`).
- Licencia: «2 MIT» → conservar MIT (`LICENSE`).
- Identificador: «2 app.repubdroid.rust» → `applicationId = "app.repubdroid.rust"`.
- Guardado: «4 dejar que el usuario elija» → sobrescribir original o guardar como copia.
- Firma y secrets: «3 el repo no tiene secrets, guíame para que dejemos eso listo.» y «Fusiona pr 1 y NO haremos nada en mi PC. Vamos a trabajar estrictamente en la nube.» → todo en la nube (VM + GitHub Actions); nada en el PC del Director.
- Skills: «usa el workflow de mi skill @orquestar-proyecto-con-agentes-multiagente con todo el proyecto, respondas siempre con mi skill @respuesta-condensada y que al final hagas una auditoría del código para optimizarlo con mi skill @optimize-rust-performance».

## Skills elegidas

- `orquestar-proyecto-con-agentes` + `orquestar-proyecto-con-agentes-multiagente` (método y relevo).
- `respuesta-condensada` (formato de respuesta en todo el hilo).
- `optimize-rust-performance` (auditoría y optimización final con mediciones reproducibles).
- `github` (operaciones con `gh` y CI).

## Etapas y «hecho cuando»

| Etapa | Qué incluye | Hecho cuando |
|---|---|---|
| E0 · Infraestructura | `AGENTS.md`, `CLAUDE.md`, `.gitattributes`, `.gitignore`, `CONTEXT.md`, ADR-0001, `README.md`, `SEGUNDA-PASADA.md`, rama `memoria` con `PLAN-MAESTRO.md` y `.lore/`, workflow `chequeos.yml` | PR abierto, CI `chequeos` en verde en rama y Director aprueba fusión |
| E1/E2 · Meta e inventario | Contratos de `repubdroid-core`, fixtures EPUB sintéticos variados (EPUB 2/3, cuadros, tablas, listas, imágenes, fuentes ofuscadas, `<script>`, DRM, dañado) y baseline EPUBCheck `5.4.0` | Cada requisito y regla tiene prueba definida en rojo antes de implementar |
| E3/E4 · Arquitectura | ADR-0001 aprobado (`docs/adr/0001-tauri2-y-saf.md`), glosario (`CONTEXT.md`), diseño de aislamiento `<iframe sandbox="allow-same-origin">` + CSP y diario de recuperación | Sin dudas abiertas de arquitectura o seguridad |
| E5/E6-v1 · Prueba vertical mínima (Etapa 1 del Director) | Abrir EPUB en Android (`ACTION_OPEN_DOCUMENT`), mostrar capítulo con su estilo en iframe aislado, alargar frase dentro de un cuadro, autoguardado local, guardar (elegir sobrescribir o copia) | Pasa EPUBCheck `5.4.0` sin errores nuevos, APK instalable probado por el Director en otro lector. **No avanzar hasta aprobación** |
| E6 · Núcleo completo | Todos los capítulos/índice, cirugía XHTML y copia raw de ZIP (`zip >= 9.10.1`), recuperación ante cierre/llamada/fallo de guardado, rechazo de DRM y zip bombs, suite automática completa | Pruebas en verde: sin cambios, edición en cuadro, frases muy largas, cierre inesperado, guardado fallido, EPUB dañado |
| E7 · Interfaz táctil | Barra sobre teclado: negrita, cursiva, títulos (`h1`–`h3`), listas (`ul`/`ol`) y cuadros detectados del propio documento; ajustes de IME/Gboard y teclado `adjustResize` | Recorrido real en emulador CI + teléfono del Director |
| E8 · Firma, rendimiento y cierre | Keystore fuera del repo en GitHub Secrets, `versionCode` creciente, emulador CI con KVM, auditoría `optimize-rust-performance`, mediciones reales y release con vuelta atrás | CI completo en verde, comparación contra línea base documentada y APK firmado instalable sobre el anterior |
| E9 · Uso real | El Director reescribe un documento completo en su teléfono y verifica estilo en otro lector | Confirmación del Director y cierre en `.lore/` |

## Riesgos principales

1. **Sobrescritura no atómica en `content://`:** validar primero en temporal local, conservar copia previa en `filesDir` y ofrecer siempre guardar como copia.
2. **Fallos de `tauri-plugin-fs` / `tauri-plugin-dialog` / `tauri-plugin-android-fs`:** evitados con plugin Kotlin SAF propio sin `detachFd()` ni `ACTION_GET_CONTENT`.
3. **Teclado en Android 15/16 (`tauri#10631`) e IME en `contenteditable`:** aplicar `adjustResize` + `WindowInsetsCompat.Type.ime()` y probar pronto en teléfono real.
4. **Muerte del renderizador WebView (`wry#1901`):** mitigado con autoguardado frecuente en diario local en Rust + `onPause`.
5. **Entorno nube sin `/dev/kvm`:** las pruebas de emulador corren en GitHub Actions (`ubuntu-24.04` x64) y la fluidez táctil final en el teléfono del Director.

## Fuentes verificadas (2027-01-01)

- `tauri-apps/plugins-workspace#3356` (`detachFd()` → 0 bytes en `content://`).
- `tauri-apps/plugins-workspace`: `FsPlugin.kt` y `DialogPlugin.kt` (`ACTION_GET_CONTENT`).
- `aiueo13/tauri-plugin-android-fs#16` (`detachFd()` sin `close()` filtra referencia del proveedor).
- `tauri-apps/tauri#10631` (edge-to-edge / `visualViewport` con teclado Android 15+).
- `tauri-apps/wry#1901` (`onRenderProcessGone` no manejado) y `RustWebView.kt`.
- `https://v2.tauri.app/develop/plugins/develop-mobile/` (NDK r28+ para páginas de 16 KB).
- `https://v2.tauri.app/security/capabilities/` (iframe vs ventana en Android).
- `https://v2.tauri.app/distribute/sign/android/` (firma Android en GitHub Actions).
- `https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/iframe` (`sandbox="allow-same-origin"` sin `allow-scripts`).
- `https://github.com/w3c/epubcheck/blob/main/CHANGELOG.md` (EPUBCheck `5.4.0`).
- `https://docs.github.com/en/actions/reference/runners/github-hosted-runners` (`/dev/kvm` en runners x64).
