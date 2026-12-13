-- Compte dans POP Forge (#1290, KB/ARCHI-FORGE-INTERFACE.md §4). Clé → valeur, dans la base locale de Forge seulement :
-- « me_vps » : le /api/me calculé par le VPS (plan, essai, analyse, annonces…), reçu avec les catalogues ;
-- « attente:<chemin> » : une préférence du compte (PUT /api/me/ui-prefs, /api/me/current-map) écrite dans Forge mais pas
-- encore envoyée au VPS (hors ligne) ; les catalogues ne l'écrasent pas tant qu'elle attend. Vide sur le VPS.
CREATE TABLE compte_local (
  cle TEXT PRIMARY KEY,
  valeur TEXT NOT NULL,
  at TEXT NOT NULL DEFAULT (datetime('now'))
);
