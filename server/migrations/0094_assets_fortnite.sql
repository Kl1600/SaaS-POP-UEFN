-- #1103 (décision de l'humain du 08/12) : POP Forge travaille en 100 % custom. Les assets Fortnite sont une option de
-- la map, fermée par défaut, que seul un humain ouvre dans les réglages. Toutes les maps repassent en mode custom, y
-- compris celles dont le brief était en mode fortnite (choix de l'humain, commentaire de #1103).
ALTER TABLE maps ADD COLUMN fortnite_assets INTEGER NOT NULL DEFAULT 0;
UPDATE style_briefs SET mode = 'custom';
