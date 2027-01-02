# Objetivo
RePubDroid es un editor de cualquier EPUB para Android. Primero corrige los errores que encontré en el primer APK. Después rehaz la interfaz completa desde cero, como si nunca hubiera existido una: la actual se ve genérica y no quiero retocarla.

Actúa como ingeniero senior de Rust, Tauri 2 y Android, y como director de diseño de producto móvil. Trabaja por fases, sin empezar una antes de terminar la anterior. Detente solo donde diga PARADA. Usa un PR para los errores y otro para la interfaz.

# Fase 1. Errores
Otro agente leyó el código y revisó el EPUB con el que encontré los errores. No ejecutó la app. Lo marcado como HIPÓTESIS tienes que comprobarlo antes de corregir.

Para cada error: reprodúcelo, escribe una prueba que falle, corrígelo y muestra que la prueba pasa. Usa diagnosing-bugs y test-driven-development.

## Error 1. Hay textos que se ven y se copian, pero no se pueden editar
Me pasó con una franja de encabezado. El párrafo de arriba y el de abajo sí se editan. La franja tiene esta forma:
<div class="meta-bar"><span>TEXTO UNO</span> <span class="meta-right">TEXTO DOS</span></div>

Causa encontrada en el código: walk_blocks, en crates/repubdroid-core/src/xhtml.rs, solo acepta un div si tiene texto directo (has_non_ws_direct_text). Un div cuyo texto está dentro de span queda fuera. También quedan fuera header, footer, section y otros contenedores, y el texto suelto que comparte contenedor con otros bloques.

Casos de prueba:
- prueba-de-estilos.epub, capítulo 3: ocho casos, de la A a la H. Según esa regla, hoy se editan B, F y G, y no se editan A, C, D, E y H. Deben editarse los ocho.
- muestra-con-diseno.epub: no se editan la franja bajo el título (div.meta-bar) ni el pie final (footer.final-disclaimer). Deben editarse y conservar su aspecto.

Cuidados:
- Conserva las etiquetas internas, sus clases y sus estilos. La franja debe seguir teniendo sus dos partes.
- No conviertas un contenedor grande en un solo bloque editable que se trague sus párrafos.
- Los bloques se identifican por número de orden (b1, b2...). Si detectas bloques nuevos, los números cambian y un borrador antiguo podría aplicarse al texto equivocado. Resuelve la compatibilidad y pruébala con un borrador creado por la versión anterior. Si un borrador no se puede ubicar con certeza, avisa y consérvalo: nunca lo apliques a ciegas ni lo borres.

## Error 2. Perdí mis ediciones
La app decía "Borrador guardado". Se cerró sola, la abrí de nuevo y mis cambios no estaban.

Lo que muestra el código: cada edición se escribe en un diario dentro de una sesión. Al abrir un EPUB se crea siempre una sesión nueva desde el archivo original, sin mirar si ese libro tiene un borrador. Los borradores solo se ofrecen en un aviso de la pantalla de inicio, y solo el más reciente.
HIPÓTESIS: el borrador existía en la sesión anterior y la app no lo relacionó con el libro. No hace falta recuperar mis cambios: hace falta que no vuelva a pasar.

Resultado esperado:
- Al abrir un libro con cambios pendientes, la app lo reconoce y me deja seguir donde quedé, sin que tenga que buscar un aviso.
- Si hay varios borradores pendientes, puedo verlos todos.
- Reconoce el libro por su contenido y no solo por el nombre del archivo.
- Ningún borrador se borra sin que yo lo confirme.
- Queda claro qué está guardado como borrador en la app y qué ya está guardado en el archivo EPUB.
- Actualizar la app conserva los borradores existentes.

Pruébalo cerrando la app a la fuerza justo después de editar, y también mientras guarda.

## Error 3. La app se cerró sola
Pasó mientras tocaba muchas veces el texto no editable del error 1. No hay registro del cierre, así que la causa es desconocida.

HIPÓTESIS: si Android mata el proceso del WebView, onRenderProcessGone en MainActivity.kt destruye la vista y llama a recreate(). No está comprobado que Tauri sobreviva a eso.

Reproduce con toques repetidos, selección de texto, rotación y teclado abierto, mirando logcat. Prueba también la caída del proceso del WebView. Si no logras reproducir mi cierre, dilo: no lo declares resuelto. En cualquier caso, un cierre no puede hacerme perder texto.

## Punto 4. Comprobar que la app muestra los estilos
Mi libro se veía sin su diseño porque el convertidor que usé reemplazó el CSS original. Ese problema es del archivo: no intentes inventar el estilo desde la app. Falta comprobar que la app sí muestra bien un EPUB con estilos.

Abre los dos EPUB en el emulador, sin el diálogo que tapó la captura anterior, y verifica:
- prueba-de-estilos.epub, capítulo 1 (CSS en archivo aparte): fondo crema, título verde con línea dorada, cuadro amarillo, cuadro rosado, tabla e imagen.
- prueba-de-estilos.epub, capítulo 2 (CSS dentro de la página y en el párrafo): título morado, cuadro lila y párrafo verde con borde punteado.
- muestra-con-diseno.epub: fondo arena, hoja blanca, títulos verde petróleo, detalles terracota, cuadros crema y verde claro, tarjeta de ejercicio con números en círculos, tabla y líneas para escribir.
- Al alargar el texto de un cuadro, el cuadro crece y nada se sale ni se encima.

Si algo falla, corrígelo. Si se ve bien, no cambies nada y deja una prueba automática que lea los colores calculados en el WebView. Revisa también que los estilos del editor no pisen los del libro más de lo necesario.

## Mejora 5. Un capítulo muy largo es un solo scroll
Mantén el scroll continuo para editar: no inventes páginas falsas ni partas el archivo. Agrega un índice que se arme con los títulos reales del texto (h1, h2, h3), para saltar entre secciones, y que muestre dónde estoy. Pruébalo con muestra-con-diseno.epub.

## Cierre de la fase 1
Ejecuta todas las pruebas y EPUBCheck sobre los EPUB guardados. Genera un APK firmado con la misma firma y un versionCode mayor que 14. Comprueba en el emulador que se instala sobre la versión 14 y conserva los borradores.

La clave de firma existe solo en los Secrets de GitHub, sin otra copia. No la cambies, no la borres ni la muestres. Propónme cómo resolver el respaldo antes de la primera Release, sin ejecutar nada.

PARADA 1: dame el APK, una tabla corta con cada error, su causa y su prueba, la propuesta para la clave y lo que debo probar en mi teléfono. Espera mi respuesta.

# Fase 2. Interfaz desde cero
Usa impeccable para dirigir el diseño y accessibility como criterio de accesibilidad. Es un rediseño total, en el modo que impeccable llama Operate: una herramienta para hacer una tarea, no una página de marketing. Si un script de impeccable no corre en este entorno, sigue sus archivos de referencia.

Conserva lo que la app hace, los textos del usuario, el motor en Rust y el formato de los archivos. Descarta la distribución, los colores, las tarjetas, los botones, la tipografía y los estilos actuales. La interfaz vieja sirve solo para saber qué funciones existen y qué no repetir.

1. Crítica. Toma fotos de cada pantalla y estado actual. Aplica critique de impeccable y revisa contra WCAG 2.2 AA. Anota qué estorba al editar.
2. Producto. Escribe PRODUCT.md: quién la usa, qué hace y en qué situación. Lo central es abrir un libro, encontrar un párrafo, reescribirlo viendo cómo queda y guardar sin miedo a perder nada, con una mano y el teclado abierto.
3. Direcciones. Diseña tres propuestas realmente distintas en estructura y carácter, no tres paletas de lo mismo. Para cada una muéstrame imágenes de tres pantallas: inicio, edición con teclado abierto, y borrador recuperado. Explica cada una en dos frases y dime cuál recomiendas.

PARADA 2: espera a que elija. No programes la interfaz antes.

4. Sistema. Escribe DESIGN.md con la dirección elegida: color, tipografía, espacios, componentes, estados, movimiento y tono de los textos.
5. Construcción. Escribe HTML, CSS y JavaScript de interfaz nuevos, y elimina los antiguos que queden sin uso. Cubre todos los estados: sin libros, cargando, editando, borrador, guardado, error, archivo dañado, libro sin estilos y recuperación.
6. Revisión independiente. Pide a un subagente con contexto limpio que revise la app contra PRODUCT.md, DESIGN.md y las dos skills de diseño, sin contarle tus justificaciones. Si no puedes usar subagentes, haz la revisión en una pasada aparte y dime que no fue independiente. Corrige lo importante y revisa de nuevo.
7. Evidencia. Entrégame fotos de antes y después desde el emulador: tema claro y oscuro, pantalla chica, letra grande del sistema y teclado abierto.

## Exigencias de la interfaz
- El libro es el protagonista y los controles ocupan poco.
- El diseño de la app no altera el estilo del libro, y el del libro no altera los controles.
- El teclado nunca tapa la línea que estoy escribiendo.
- Se nota qué se puede editar sin llenar la página de bordes.
- No se muestran datos técnicos, como milisegundos de Rust o "diario actualizado".
- Textos en español, cortos y claros. Cada error dice qué pasó y qué puedo hacer.
- Controles cómodos de tocar, contraste suficiente, foco visible, TalkBack y respeto por la opción de reducir movimiento.
- Evita el aspecto típico hecho por IA: degradados decorativos, tarjetas dentro de tarjetas, todo redondeado, iconos de relleno y paleta azul con gris por defecto.
- La app sigue siendo rápida. Mide apertura, escritura y scroll antes y después, y corrige cualquier retroceso.

PARADA 3: dame el APK, las fotos y el informe. Espera mi prueba en el teléfono.

# Reglas para todo el trabajo
- Nunca perder texto del usuario pesa más que cualquier otra mejora.
- No subas al repo mis libros, datos personales ni claves. Usa solo EPUB inventados.
- No agregues funciones que no pedí. Anótalas en docs/SEGUNDA-PASADA.md.
- No fusiones PR ni publiques Releases sin mi sí explícito. Las Releases quedan para después de que yo pruebe esta versión.
- No desactives ni debilites pruebas para que pasen.
- Si fallas dos veces con la misma solución, para, revisa la causa y cambia de enfoque.
- Da a subagentes las búsquedas largas y las revisiones, para no llenar el hilo principal.
- En cada PARADA y al cerrar cada fase, o antes si el hilo se compactó o pierdes detalles, actualiza HANDOFF.md, sube el trabajo y dame el mensaje para abrir el hilo siguiente. Autorizo los commits y el push a la rama de trabajo y a la rama memoria que eso necesite, nada más.

# Informe de cada parada
Separa qué comprobaste y cómo, qué sigue siendo hipótesis y qué falta probar en un teléfono real. No digas que algo funciona si solo compiló. Háblame en español, directo y breve.
