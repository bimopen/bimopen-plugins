<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Formatos de exportación

Archivo ▸ Exportar lista una fila por formato; cada una escribe la vista abierta (formatos 3D: la vista 3D activa, si no la predeterminada).

| Fila | Archivo | Contenido |
|---|---|---|
| OBJ… | `.obj` | triángulos de la vista 3D, un grupo por elemento, materiales por nombre; metros, Z hacia arriba |
| STL… | `.stl` | triángulos de la vista 3D, binario, milímetros |
| STEP… | `.stp` | vista 3D, un sólido facetado por elemento, milímetros |
| ACIS (SAT)… | `.sat` | vista 3D, un cuerpo por elemento, milímetros |
| FBX… | `.fbx` | vista 3D, una malla y un material por elemento, para programas de visualización |
| DGN… | `.dgn` | la planta, sección u hoja abierta: líneas, formas y textos, un nivel por capa CAD |
| DWFx… | `.dwfx` | cada planta, sección y hoja (o las elegidas), una página cada una, una capa por categoría |
| HTML… | `.html` | cada planta, sección y hoja en una página web con índice |
| Informe de habitaciones/áreas… | `.htm` | la planta de cada nivel con sus habitaciones y áreas (número, nombre, área, perímetro, volumen) y totales |
| gbXML… | `.xml` | habitaciones como espacios energéticos, zonas por departamento, superficies tipificadas muro interior/exterior, forjado, techo, cubierta |

Archivo ▸ Imprimir ▸ Impresión por lotes… imprime en orden una lista de proyectos, cada uno con su configuración, en un PDF por proyecto, y escribe `batchprint.log`. Comando: `batchprint {"files":[…],"set":…,"out":…,"reverse":…}`.

La ventana DWG / DXF añade: escala de tipos de línea (espacio modelo, espacio papel, definiciones escaladas), tratamiento de textos (mantener aspecto o editabilidad), habitaciones y áreas como polilíneas y, para vistas 3D, polimallas o sólidos ACIS.
