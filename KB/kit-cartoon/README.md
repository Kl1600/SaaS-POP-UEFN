# Kit cartoon : scène témoin (#1021)

Île de 3 × 2 dalles posée le 07/12/2026 dans le projet de test TestPopHub (UEFN 44.00), avec les 13 pièces du kit
cartoon (`server/skills/blender/cartoon_*.py`, compétence studio3d §9) importées par POP Forge 0.3.82 : dalles
d'herbe, de terre et de chemin, bordures et coins d'île, clôture, haie, arbre, buisson, rocher, tournesols, pastille de
prix et panneau de boutique. Tout a été retiré ensuite (projet remis à l'identique).

- `ile-trois-quarts.jpg` : vue de trois quarts.
- `ile-sud-est.jpg` : vue basse ; les bordures et les coins se raccordent sans trou.
- `coins-dessus.jpg` : deux coins vus de dessus, arrondis vers l'extérieur (lacets du §9).

Constats : chaque mesh arrive avec sa collision `UCX_` reconnue (une collision convexe) ; UEFN crée en plus un
`EntityPrefab` nommé `<mesh>1` à chaque import. L'export Blender inverse Y : ce qui regarde -Y dans le script regarde
+Y dans le niveau.
