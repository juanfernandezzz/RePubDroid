# Origen de las skills en `.agents/skills/`

Copiadas el 2027-01-02 desde clones superficiales (`--depth=1`) en carpeta temporal fuera del proyecto, sin ejecutar instaladores ni activar hooks o plugins. Cada carpeta conserva el archivo `LICENSE` original (e `impeccable` conserva también `NOTICE.md`).

| Skill | Repositorio | Carpeta copiada | Commit | Licencia | Verificación |
|---|---|---|---|---|---|
| `impeccable` | https://github.com/pbakaus/impeccable | `.agents/skills/impeccable` | `b6ac55db8e4d880695f2a5f03dc39e9facf0e839` | Apache-2.0 (`LICENSE` + `NOTICE.md`) | `SKILL.md` (68 líneas) OK; 33 referencias verificadas, 0 faltantes. Nota: `skills/impeccable` no existía en el repo; se copió el paquete neutro `.agents/skills/impeccable`. |
| `accessibility` | https://github.com/affaan-m/ECC | `skills/accessibility` | `d2ea884e813acaef74362f09a53f4a5d6626ecdd` | MIT (`LICENSE`) | `SKILL.md` (162 líneas) OK; 0 referencias faltantes. |
| `rust-patterns` | https://github.com/affaan-m/ECC | `skills/rust-patterns` | `d2ea884e813acaef74362f09a53f4a5d6626ecdd` | MIT (`LICENSE`) | `SKILL.md` (500 líneas) OK; 0 referencias faltantes. |
| `rust-testing` | https://github.com/affaan-m/ECC | `skills/rust-testing` | `d2ea884e813acaef74362f09a53f4a5d6626ecdd` | MIT (`LICENSE`) | `SKILL.md` (501 líneas) OK; 0 referencias faltantes. |
| `diagnosing-bugs` | https://github.com/mattpocock/skills | `skills/engineering/diagnosing-bugs` | `558baad362af1352fb24c7998d758ba15ed8d581` | MIT (`LICENSE`) | `SKILL.md` (138 líneas) OK; `scripts/hitl-loop.template.sh` presente (`GLOSSARY.md` se menciona como archivo opcional del proyecto destino; en este repo equivale a `CONTEXT.md`). |
| `test-driven-development` | https://github.com/obra/superpowers | `skills/test-driven-development` | `522986dabe61efd8bee711a6ffe30df679cf6195` | MIT (`LICENSE`) | `SKILL.md` (330 líneas) OK; `writing-good-tests.md` verificado. |
| `verification-before-completion` | https://github.com/obra/superpowers | `skills/verification-before-completion` | `522986dabe61efd8bee711a6ffe30df679cf6195` | MIT (`LICENSE`) | `SKILL.md` (120 líneas) OK; 0 referencias faltantes. |
| `ponytail` | https://github.com/DietrichGebert/ponytail | `skills/ponytail` | `c01848810e995f356b91dfcf5d1d24fa8c5dda67` | MIT (`LICENSE`) | `SKILL.md` (52 líneas) OK; 0 referencias faltantes. |

## Nota de uso
- No hay duplicados ni enlaces simbólicos dentro de `.agents/skills/`.
- `impeccable/scripts/impeccable` fue copiado tal cual del repo sin ejecutarse; si no corre en el entorno nuevo, seguir sus archivos en `reference/`.
