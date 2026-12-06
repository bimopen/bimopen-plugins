<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Exportformate

Datei ▸ Exportieren listet eine Zeile pro Format; jede schreibt die geöffnete Ansicht (3D-Formate: die aktive 3D-Ansicht, sonst die Standardansicht).

| Zeile | Datei | Inhalt |
|---|---|---|
| OBJ… | `.obj` | Dreiecke der 3D-Ansicht, eine Gruppe pro Element, Materialien nach Namen; Meter, Z nach oben |
| STL… | `.stl` | Dreiecke der 3D-Ansicht, binär, Millimeter |
| STEP… | `.stp` | 3D-Ansicht, ein facettierter Volumenkörper pro Element, Millimeter |
| ACIS (SAT)… | `.sat` | 3D-Ansicht, ein Körper pro Element, Millimeter |
| FBX… | `.fbx` | 3D-Ansicht, ein Netz und ein Material pro Element, für Visualisierungsprogramme |
| DGN… | `.dgn` | der geöffnete Grundriss, Schnitt oder Plan: Linien, Formen und Texte, eine Ebene pro CAD-Layer |
| DWFx… | `.dwfx` | jeder Grundriss, Schnitt und Plan (oder die gewählten), je eine Seite, ein Layer pro Kategorie |
| HTML… | `.html` | jeder Grundriss, Schnitt und Plan als eine Webseite mit Index |
| Raum-/Flächenbericht… | `.htm` | der Grundriss jeder Ebene mit Räumen und Flächen (Nummer, Name, Fläche, Umfang, Volumen) und Summen |
| gbXML… | `.xml` | Räume als Energieräume, Zonen nach Abteilung, Flächen typisiert als Innen-/Außenwand, Decke, Unterdecke, Dach |

Datei ▸ Drucken ▸ Stapeldruck… druckt eine Liste von Projekten der Reihe nach, jedes mit eigenen Druckeinstellungen, in ein PDF pro Projekt und schreibt `batchprint.log`. Befehl: `batchprint {"files":[…],"set":…,"out":…,"reverse":…}`.

Das DWG/DXF-Fenster ergänzt: Linientypskalierung (Modellbereich, Papierbereich, skalierte Definitionen), Textbehandlung (Aussehen oder Bearbeitbarkeit erhalten), Räume und Flächen als Polylinien und für 3D-Ansichten Polynetze oder ACIS-Körper.
