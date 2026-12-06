<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Formats d'export

Fichier ▸ Exporter liste une ligne par format ; chacune écrit la vue ouverte (formats 3D : la vue 3D active, sinon celle par défaut).

| Ligne | Fichier | Contenu |
|---|---|---|
| OBJ… | `.obj` | triangles de la vue 3D, un groupe par élément, matériaux par nom ; mètres, Z vers le haut |
| STL… | `.stl` | triangles de la vue 3D, binaire, millimètres |
| STEP… | `.stp` | vue 3D, un solide facetté par élément, millimètres |
| ACIS (SAT)… | `.sat` | vue 3D, un corps par élément, millimètres |
| FBX… | `.fbx` | vue 3D, un maillage et un matériau par élément, pour les logiciels de visualisation |
| DGN… | `.dgn` | le plan, la coupe ou la feuille ouverte : lignes, formes et textes, un niveau par calque CAO |
| DWFx… | `.dwfx` | chaque plan, coupe et feuille (ou ceux choisis), une page chacun, un calque par catégorie |
| HTML… | `.html` | chaque plan, coupe et feuille dans une page web avec index |
| Rapport pièces/surfaces… | `.htm` | le plan de chaque niveau avec ses pièces et surfaces (numéro, nom, surface, périmètre, volume) et totaux |
| gbXML… | `.xml` | pièces comme espaces énergétiques, zones par service, surfaces typées mur intérieur/extérieur, dalle, plafond, toit |

Fichier ▸ Imprimer ▸ Impression par lots… imprime dans l’ordre une liste de projets, chacun avec ses réglages, en un PDF par projet, et écrit `batchprint.log`. Commande : `batchprint {"files":[…],"set":…,"out":…,"reverse":…}`.

La fenêtre DWG / DXF ajoute : échelle des types de ligne (espace objet, espace papier, définitions mises à l’échelle), traitement des textes (garder l’aspect ou la modifiabilité), pièces et surfaces en polylignes et, pour les vues 3D, polymaillages ou solides ACIS.
