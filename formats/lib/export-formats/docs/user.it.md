<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Formati di esportazione

File ▸ Esporta elenca una riga per formato; ognuna scrive la vista aperta (formati 3D: la vista 3D attiva, altrimenti quella predefinita).

| Riga | File | Contenuto |
|---|---|---|
| OBJ… | `.obj` | triangoli della vista 3D, un gruppo per elemento, materiali per nome; metri, Z in alto |
| STL… | `.stl` | triangoli della vista 3D, binario, millimetri |
| STEP… | `.stp` | vista 3D, un solido sfaccettato per elemento, millimetri |
| ACIS (SAT)… | `.sat` | vista 3D, un corpo per elemento, millimetri |
| FBX… | `.fbx` | vista 3D, una mesh e un materiale per elemento, per i programmi di visualizzazione |
| DGN… | `.dgn` | la pianta, sezione o tavola aperta: linee, forme e testi, un livello per layer CAD |
| DWFx… | `.dwfx` | ogni pianta, sezione e tavola (o quelle scelte), una pagina ciascuna, un layer per categoria |
| HTML… | `.html` | ogni pianta, sezione e tavola in una pagina web con indice |
| Report locali/aree… | `.htm` | la pianta di ogni livello con locali e aree (numero, nome, area, perimetro, volume) e totali |
| gbXML… | `.xml` | locali come spazi energetici, zone per reparto, superfici tipizzate muro interno/esterno, solaio, controsoffitto, tetto |

File ▸ Stampa ▸ Stampa in serie… stampa in ordine un lavoro di progetti, ognuno con le sue impostazioni, in un PDF per progetto, e scrive `batchprint.log`. Comando: `batchprint {"files":[…],"set":…,"out":…,"reverse":…}`.

La finestra DWG / DXF aggiunge: scala dei tipi di linea (spazio modello, spazio carta, definizioni scalate), trattamento dei testi (mantenere aspetto o modificabilità), locali e aree come polilinee e, per le viste 3D, polymesh o solidi ACIS.
