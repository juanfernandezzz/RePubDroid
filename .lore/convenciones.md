# Convenciones · RePubDroid

- **Idioma:** español latino neutro, con «tú», en respuestas, documentación y textos de la app. En código, nombres técnicos claros (`repubdroid`).
- **Repositorio público:** nunca subir documentos del Director, claves (`.jks`, `.keystore`, `keystore.properties`), contraseñas ni datos personales. Pruebas solo con EPUB sintéticos.
- **Git y PR:** fin de línea LF (`.gitattributes`). Quien implementa sube solo a su rama (`feat/...`, `fix/...`). El PR se abre con `chequeos` en verde; la fusión espera el sí del Director.
- **Memoria:** solo quien orquesta escribe `.lore/` y `PLAN-MAESTRO.md` en la rama `memoria`. Topes: `SUMMARY.md` <= 40 líneas, `ESTADO-ACTUAL.md` <= 60, resto <= 200.
- **Relevo (`multiagente`):** cuando el Director pide handoff, subir trabajo y `HANDOFF.md` (<= 60 líneas) en la rama de trabajo; borrar `HANDOFF.md` antes del PR.
- **Evidencia:** separar comprobado / cómo / sin probar. No bajar umbrales, no silenciar avisos ni omitir pruebas. Todo cambio de comportamiento lleva prueba en rojo antes y en verde después.
- **Pasos del Director:** de a uno y en lenguaje simple.
- **Alcance:** no añadir funciones no pedidas; aparcar ideas en `docs/SEGUNDA-PASADA.md`.
