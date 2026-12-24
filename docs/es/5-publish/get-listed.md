> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/5-publish/get-listed.md) es la referencia autorizada.

# Conseguir el listado

Esta página ahora forma parte de [Publicar un plugin](../publishing.md).

## Cómo se verá tu listado

Dos archivos deciden eso, y ambos ya los tienes junto a `plugin.toml`.
Ninguno se nombra en ningún sitio del manifiesto — el empaquetador los
recoge por cómo se llaman, y el registro los relee del paquete que
acaba de verificar. Nunca escribes una URL, y nadie puede escribir una
por ti.

**El icono** — la imagen en la tarjeta de tu plugin. Cualquiera de:

<!-- doctest: illustrative reason="the accepted filenames, not a command; spec/icon-formats.yaml is the list both the packer and the registry read" -->
```
icon.png    icon.webp    icon.svg    icon.jpg    icon.ico
```

`astra-plugin new` genera un `icon.svg` de marcador de posición para que
haya algo que reemplazar. Dibújalo cuadrado; se muestra a
aproximadamente 64 píxeles, así que quiere una silueta marcada en lugar
de detalle fino, y debería leerse bien tanto en fondo claro como en
fondo oscuro porque la tienda sigue el tema del usuario. Un PNG con fondo
transparente es la respuesta habitual.

Si distribuyes un SVG, mantenlo estático: sin `<script>`, sin
manejadores `on*`, sin `<foreignObject>`, y sin referencia a nada fuera
de tu máquina. Un icono que lleve algo de eso se descarta y tu plugin se
lista sin imagen. No hace fallar tu release — un archivo decorativo no es
una barrera para distribuir software — pero recibes un aviso que lo dice,
y nadie ve tu icono.

**Mantenlo por debajo de 8 KiB** (8.192 bytes). El icono de cada entrada se
incrusta en un único catálogo firmado que cada instalación de Astra descarga
entero, así que un icono grande lo paga cada usuario de cada plugin. Uno más
grande se descarta igual — tu release se lista, con una letra en la tarjeta en
lugar de tu imagen — y `astra-plugin build` te avisa antes de etiquetar.
Expórtalo a 128×128: como WebP con calidad 80 son unos pocos kilobytes incluso
para arte detallado, y un diseño plano suele ser aún más pequeño como SVG.

**`README.md`** — la página de tu plugin, mostrada cuando alguien hace
clic en la tarjeta. Es lo que lee una persona mientras decide si
instalarte, lo que lo hace más valioso que el resumen de una línea.

Se renderiza como markdown al estilo GitHub, tablas incluidas.

**Astra no muestra ninguna imagen del README, solo su texto alternativo.**
Donde iría una imagen, la tienda escribe el texto entre los corchetes. Ese
texto es todo lo que un lector sabrá de tu captura, y una imagen con el
texto alternativo vacío, `![](docs/editor.png)`, no muestra nada. Escribe
el texto alternativo como la frase que quieres que se lea, no como un
nombre de archivo ni como la palabra «captura»:

<!-- doctest: illustrative reason="markdown an author writes in their own README; there is nothing here for a runner to execute" -->
```markdown
![The command editor, mid-roll](docs/editor.png)
![The trigger firing on a natural 20](docs/trigger.png)
```

El registro aplica tres reglas al derivar tu listado. Las dos primeras
deciden qué muestra una versión de Astra anterior a este cambio, porque esas
versiones todavía muestran las imágenes alojadas en GitHub:

- **Enlaza las imágenes con una ruta relativa**, y súbelas a tu
  repositorio. Se reescriben para apuntar exactamente al commit desde el
  que se compiló tu release, así que una imagen no puede cambiar después
  de que alguien aprobó el listado.
- **Las imágenes alojadas en cualquier sitio que no sea GitHub se
  descartan** y se reemplazan por su texto alternativo. Insignias de
  build incluidas. Es una regla de privacidad más que de seguridad: cada
  imagen remota en un README renderizado es una petición desde la
  máquina de un usuario, hecha antes de que haya instalado nada.
- **El HTML sin procesar se elimina.** Usa markdown para el diseño.

Los README largos se truncan a 16 KB en un límite de línea, con un enlace
al resto en GitHub.

## Vincula tu repositorio

[Vincula tu repositorio](../publishing.md#vincula-tu-repositorio).

## Dar acceso a un agente

[Dar acceso a un agente](../publishing.md#dar-acceso-a-un-agente).
