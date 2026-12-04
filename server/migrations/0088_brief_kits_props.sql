-- #914 : kits de props et décoration choisis dans le brief de style (au plus 2), en liste JSON de noms de kit
-- (`server/data/kits_props.json`).
ALTER TABLE style_briefs ADD COLUMN props_kits TEXT NOT NULL DEFAULT '[]';
